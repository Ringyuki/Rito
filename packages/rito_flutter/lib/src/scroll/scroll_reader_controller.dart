import 'dart:async';
import 'dart:ui' show Offset;

import 'package:flutter/foundation.dart';
import 'package:flutter/scheduler.dart';

import '../font/artifact_font_cache.dart';
import '../native/session_lane.dart';
import '../protocol/artifact_models.dart';
import '../protocol/hit_resolver.dart';
import '../protocol/request_models.dart';
import '../protocol/revision_layout.dart';
import '../protocol/text_interaction.dart';
import '../reader/page_source.dart';
import '../reader_session.dart';
import 'scroll_windows.dart';

/// A window's artifact as the scroll view holds it: [committable] while the
/// session can still make it the visible page (it was peeked and not yet
/// committed).
final class _Held {
  _Held(this.artifact, {required this.committable});

  final RitoPreparedArtifact artifact;
  bool committable;
}

/// The state behind a [RitoScrollReaderView]: a scrolled revision's windows,
/// the artifacts of the ones near the reading line, and which window the
/// reader reads.
///
/// It runs the session's work one operation at a time; it loads a window
/// when the view asks for it and lets go of the ones far from the reading
/// line; the window under the reading line becomes the session's visible
/// page; and it lays the rest of the book out in the background, taking
/// the whole book's windows when that layout catches up. Listeners hear
/// every change of [windows] and every window that lands.
///
/// The controller does not own the session: dispose the controller, then
/// the session.
final class RitoScrollReaderController extends ChangeNotifier {
  RitoScrollReaderController(
    this.session, {
    required RitoLayoutRequest layout,
    required this.devicePixelRatio,
    this.paginationQuantum = 4,
    bool layOutBook = true,
  }) : _layout = layout,
       _visible = session.firstArtifact,
       _reading = session.firstArtifact.artifact.localSpreadIndex,
       _paginationComplete = !layOutBook {
    unawaited(_enqueue(_takeLayout));
    unawaited(
      SchedulerBinding.instance.endOfFrame.then((_) => _schedulePagination()),
    );
  }

  final RitoReaderSession session;

  /// Device pixels a logical pixel of the screen the view draws on.
  final double devicePixelRatio;

  /// The most pages a background pagination step lays out.
  final int paginationQuantum;

  /// Windows further than this from the reading window are let go.
  static const int reach = 2;

  final RitoLayoutRequest _layout;
  RitoPreparedArtifact _visible;
  RitoScrollWindows? _windows;
  int _reading;
  final Map<int, _Held> _held = <int, _Held>{};
  final Set<int> _loading = <int>{};
  Future<void> _queue = Future<void>.value();

  /// Whether the book is laid out behind the reader: done, failed and
  /// reported, or not asked for (`layOutBook: false` reads one chapter).
  bool _paginationComplete;
  bool _disposed = false;

  /// The windows of the layout the reader reads; null until it is read.
  RitoScrollWindows? get windows => _windows;

  /// The window the reading line is in: the session's visible page.
  int get readingSpread => _reading;

  /// The page on the session's screen.
  RitoPreparedArtifact get visible => _visible;

  /// Where the reading line sits in the viewport, in device pixels: the
  /// content box's block start.
  double get readingLine =>
      (_windows?.axis == RitoScrollAxis.left
          ? _layout.marginRight
          : _layout.marginTop) *
      devicePixelRatio;

  /// Where the reader reads, once the strip last came to rest: the line at
  /// the reading line, else the window's own reading point. Null until the
  /// strip first rests.
  ValueListenable<RitoLocator?> get position => _position;
  final ValueNotifier<RitoLocator?> _position = ValueNotifier<RitoLocator?>(
    null,
  );

  /// The strip came to rest at device offset [offset]: where the reader
  /// reads now becomes [position].
  void settle(double offset) {
    unawaited(
      _enqueue(() async {
        final locator = await _readingPosition(offset);
        if (locator != null && !_disposed) _position.value = locator;
      }),
    );
  }

  /// The link, note or image at [point] of window [spreadIndex] (its
  /// display-list space), if the window is loaded and there is one.
  Future<RitoTapTarget?> targetAt(int spreadIndex, Offset point) {
    return _enqueue(() async {
      final artifact = windowArtifact(spreadIndex);
      if (artifact == null || _disposed) return null;
      final records = await session.readPage(
        artifact,
        artifact.artifact.localPageIndex,
      );
      return RitoHitResolver(<RitoPageRecords>[
        records,
      ]).resolve(x: point.dx, y: point.dy, linkSlack: 8);
    });
  }

  Future<RitoLocator?> _readingPosition(double offset) async {
    final window = _windows?.windowAt(offset + readingLine);
    if (window == null || _disposed) return null;
    final artifact = windowArtifact(window.spreadIndex);
    if (artifact == null) return null;
    if (_windows?.axis == RitoScrollAxis.down) {
      // The reading line, a pixel in from the content box's start.
      final point = RitoTextPoint(
        pageIndex: artifact.artifact.localPageIndex,
        x: _layout.marginLeft + 1,
        y: (offset + readingLine - window.start) / devicePixelRatio,
      );
      final result = await session.textInteraction(
        artifact,
        RitoCaretQuery(point),
      );
      if (result is RitoCaretResult) {
        return RitoLocator(
          href: result.caret.href,
          sourcePoint: result.caret.sourcePoint,
        );
      }
    }
    return artifact.artifact.locator;
  }

  /// The artifact of window [spreadIndex]; null while it loads, and the
  /// listeners hear when it lands. Only windows near the reading line load.
  RitoPreparedArtifact? windowArtifact(int spreadIndex) {
    if (spreadIndex == _visible.artifact.localSpreadIndex) return _visible;
    final held = _held[spreadIndex];
    if (held != null) return held.artifact;
    if ((spreadIndex - _reading).abs() <= reach && _loading.add(spreadIndex)) {
      unawaited(_enqueue(() => _load(spreadIndex)));
    }
    return null;
  }

  /// The strip is at device offset [offset]: the window under the reading
  /// line becomes the visible page.
  void read(double offset) {
    final window = _windows?.windowAt(offset + readingLine);
    if (window == null || window.spreadIndex == _reading) return;
    _reading = window.spreadIndex;
    unawaited(_enqueue(_commitReading));
  }

  Future<void> _takeLayout() async {
    if (_disposed) return;
    final windows = await _windowsOf(_visible);
    if (_disposed || windows == null) return;
    _windows = windows;
    _reading = _visible.artifact.localSpreadIndex;
    notifyListeners();
  }

  /// The windows laid out so far behind [page]: the chapter read first, or
  /// the whole book once its layout is taken, which holds every page from
  /// the start.
  Future<RitoScrollWindows?> _windowsOf(RitoPreparedArtifact page) async {
    final layout = await session.revisionLayout(page, whole: false);
    return RitoScrollWindows.of(
      layout,
      windowLength: layout.scrollAxis == RitoScrollAxis.left
          ? _layout.viewportWidth
          : _layout.viewportHeight,
      ratio: devicePixelRatio,
    );
  }

  Future<void> _load(int spreadIndex) async {
    try {
      if (_disposed || (spreadIndex - _reading).abs() > reach) return;
      final peeked = await session.peekSpread(
        from: _visible,
        requestId: session.takeRequestId(),
        spreadIndex: spreadIndex,
      );
      _held[spreadIndex] = _Held(peeked, committable: true);
      if (!_disposed) notifyListeners();
    } on Object catch (error, stack) {
      _report(error, stack, 'loading a scrolled window');
    } finally {
      _loading.remove(spreadIndex);
    }
  }

  /// Makes the reading window the visible page, and lets go of the windows
  /// that are no longer near it.
  Future<void> _commitReading() async {
    final target = _reading;
    if (_disposed || target == _visible.artifact.localSpreadIndex) return;
    RitoPreparedArtifact? repeeked;
    try {
      var held = _held[target];
      if (held == null || !held.committable) {
        final peeked = await session.peekSpread(
          from: _visible,
          requestId: session.takeRequestId(),
          spreadIndex: target,
        );
        repeeked = held?.artifact;
        held = _Held(peeked, committable: true);
      }
      _held.remove(target);
      final previous = _visible;
      _visible = await session.commitSpread(
        from: previous,
        spread: held.artifact,
      );
      _held[previous.artifact.localSpreadIndex] = _Held(
        previous,
        committable: false,
      );
      final far = _held.keys
          .where((spreadIndex) => (spreadIndex - _reading).abs() > reach)
          .toList();
      await _letGo(<RitoPreparedArtifact>[
        ?repeeked,
        for (final spreadIndex in far) _held.remove(spreadIndex)!.artifact,
      ]);
    } on Object catch (error, stack) {
      _report(error, stack, 'reading a scrolled window');
      if (repeeked != null) await _letGo(<RitoPreparedArtifact>[repeeked]);
    }
  }

  /// Releases pages the controller no longer hands out. The listeners hear
  /// first: until the view has built again it still paints them, and a
  /// released page has no images to paint.
  Future<void> _letGo(List<RitoPreparedArtifact> pages) async {
    if (!_disposed) notifyListeners();
    for (final page in pages) {
      await _releaseQuietly(page);
    }
  }

  void _schedulePagination() {
    if (_paginationComplete || _disposed) return;
    // Each step waits for the isolate's next task, so the frames and input
    // that came in meanwhile go first.
    Timer(Duration.zero, () {
      if (_paginationComplete || _disposed) return;
      unawaited(_enqueue(_paginateOnce).then((_) => _schedulePagination()));
    });
  }

  Future<void> _paginateOnce() async {
    if (_paginationComplete || _disposed) return;
    try {
      final step = await RitoSessionPageSource(
        session,
      ).paginate(_visible, paginationQuantum);
      final adopted = step.adopted;
      if (adopted != null) await _adopt(adopted);
      if (step.complete) _paginationComplete = true;
    } on Object catch (error, stack) {
      // The book stays readable chapter by chapter without it.
      _paginationComplete = true;
      _report(error, stack, 'laying the book out in the background');
    }
  }

  /// The whole book's layout caught up: its windows replace the chapter's,
  /// all at once, and the windows held for the chapter are let go.
  Future<void> _adopt(RitoPreparedArtifact adopted) async {
    final windows = await _windowsOf(adopted);
    final replaced = <RitoPreparedArtifact>[
      _visible,
      for (final held in _held.values) held.artifact,
    ];
    _held.clear();
    _visible = adopted;
    if (windows != null) _windows = windows;
    _reading = adopted.artifact.localSpreadIndex;
    await _letGo(<RitoPreparedArtifact>[
      for (final page in replaced)
        if (!identical(page, adopted)) page,
    ]);
  }

  Future<void> _releaseQuietly(RitoPreparedArtifact artifact) async {
    try {
      await session.releaseArtifact(artifact);
    } on RitoNativeSessionInvalidatedException {
      // The session failed, which whoever was using it was told, and took
      // its pages with it.
    } on Object catch (error, stack) {
      _report(error, stack, 'releasing a scrolled window');
    }
  }

  Future<T> _enqueue<T>(Future<T> Function() operation) {
    final run = _queue.then((_) => operation());
    _queue = run.then<void>((_) {}, onError: (Object _) {});
    return run;
  }

  void _report(Object error, StackTrace stack, String context) {
    FlutterError.reportError(
      FlutterErrorDetails(
        exception: error,
        stack: stack,
        library: 'rito_flutter',
        context: ErrorDescription(context),
      ),
    );
  }

  /// Stops background layout and lets go of the held windows. The visible
  /// page stays with the session.
  @override
  void dispose() {
    _disposed = true;
    _position.dispose();
    final held = _held.values.map((entry) => entry.artifact).toList();
    _held.clear();
    for (final artifact in held) {
      unawaited(_enqueue(() => _releaseQuietly(artifact)));
    }
    super.dispose();
  }
}

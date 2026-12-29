// Keep protocol model dependencies explicit even though gateway.dart re-exports
// them for public API convenience.
// ignore_for_file: unnecessary_import

import 'dart:async';
import 'dart:math' as math;
import 'dart:typed_data';

import 'font/artifact_font_cache.dart';
import 'image/artifact_image_cache.dart';
import 'native/bindings.dart'
    show RitoNativeException, ritoNativeStatusResourcePending;
import 'native/gateway.dart';
import 'protocol/annotation_target.dart';
import 'protocol/artifact_models.dart';
import 'protocol/background_models.dart';
import 'protocol/exact_source_range.dart';
import 'protocol/font_catalog.dart';
import 'protocol/footnote_decoder.dart';
import 'protocol/foreground_models.dart';
import 'protocol/navigation_query.dart';
import 'protocol/publication_models.dart';
import 'protocol/request_models.dart';
import 'protocol/revision_layout.dart';
import 'protocol/search.dart';
import 'protocol/text_geometry.dart';
import 'protocol/text_interaction.dart';

typedef RitoArtifactResourceReader =
    Future<RitoResource> Function(RitoResourceRef reference);

/// Optional host hook for preparing artifact resources such as decoded images.
///
/// Rito prepares declared fonts by default and images when an image cache is
/// configured on session open. Other resources are prepared only when the host
/// supplies this hook. The callback enforces artifact ownership and resource
/// declaration checks before crossing the gateway.
typedef RitoArtifactResourcePreparer =
    Future<void> Function({
      required RitoArtifact artifact,
      required RitoArtifactResourceReader readResource,
    });

/// One host-owned background result whose optional candidate has completed
/// resource and font preparation but has not been made visible.
final class RitoPreparedBackgroundAdvance {
  RitoPreparedBackgroundAdvance._({required this.advance, this.artifact});

  final RitoBackgroundAdvance advance;
  final RitoPreparedArtifact? artifact;

  /// Whether [adoptBackground] would put different content on screen.
  ///
  /// False is the ordinary handoff — the same page renumbered onto the
  /// whole-book layout — and adopting it is invisible to the reader.
  /// True means pagination resolved the reading position onto another
  /// page; adopt it and the reader is moved. A reader app that must not
  /// move the page unprompted should release the candidate instead.
  bool get movesVisibleContent => advance.movesVisibleContent;
  bool _consumed = false;
}

final class RitoReaderSession {
  static const int _maxRequestId = 0x7fffffffffffffff;

  RitoReaderSession._({
    required this.gateway,
    required RitoArtifact firstArtifact,
    required RitoArtifactFontCache fontCache,
    required RitoArtifactImageCache? imageCache,
    required double imagePixelRatio,
    required RitoArtifactResourcePreparer? resourcePreparer,
  }) : _sessionId = firstArtifact.sessionId,
       _latestRequestId = firstArtifact.requestId,
       _takenRequestId = firstArtifact.requestId,
       _fontCache = fontCache,
       _imageCache = imageCache,
       _imagePixelRatio = imagePixelRatio,
       _resourcePreparer = resourcePreparer,
       _liveArtifacts = <int>{firstArtifact.artifactId};

  static Future<RitoReaderSession> open({
    required RitoReaderGateway gateway,
    required Uint8List publicationBytes,
    required RitoArtifactRequest request,
    RitoArtifactFontCache? fontCache,
    RitoArtifactImageCache? imageCache,
    double imagePixelRatio = 1,
    RitoArtifactResourcePreparer? resourcePreparer,
    RitoPinnedFontPolicy? pinnedFontPolicy,
  }) {
    return _openWith(
      gateway: gateway,
      request: request,
      fontCache: fontCache,
      imageCache: imageCache,
      imagePixelRatio: imagePixelRatio,
      resourcePreparer: resourcePreparer,
      pinnedFontPolicy: pinnedFontPolicy,
      openNative: (request) => gateway.open(
        publicationBytes: publicationBytes,
        request: request,
        pinnedFontPolicy: pinnedFontPolicy,
      ),
    );
  }

  /// Opens a publication split by `@ritojs/pack` from its skeleton shard.
  ///
  /// The skeleton carries every chapter, stylesheet and font and every
  /// image's dimensions, so opening, seeking, turning and whole-book
  /// pagination never wait on the network. An image is loaded through
  /// [loadShards] the first time a page needs it, and the read is retried,
  /// so the rest of the session API behaves exactly as for [open]. A
  /// sharded open always pins faces.
  static Future<RitoReaderSession> openShards({
    required RitoReaderGateway gateway,
    required Uint8List skeletonBytes,
    Uint8List? skeletonKey,
    required RitoShardLoader loadShards,
    required RitoArtifactRequest request,
    required RitoPinnedFontPolicy pinnedFontPolicy,
    RitoArtifactFontCache? fontCache,
    RitoArtifactImageCache? imageCache,
    double imagePixelRatio = 1,
    RitoArtifactResourcePreparer? resourcePreparer,
  }) {
    if (gateway is! RitoShardedPublicationGateway) {
      throw ArgumentError.value(
        gateway,
        'gateway',
        'cannot open a publication from shards',
      );
    }
    final shardedGateway = gateway as RitoShardedPublicationGateway;
    return _openWith(
      gateway: gateway,
      request: request,
      fontCache: fontCache,
      imageCache: imageCache,
      imagePixelRatio: imagePixelRatio,
      resourcePreparer: resourcePreparer,
      pinnedFontPolicy: pinnedFontPolicy,
      openNative: (request) => shardedGateway.openShards(
        skeletonBytes: skeletonBytes,
        skeletonKey: skeletonKey,
        request: request,
        pinnedFontPolicy: pinnedFontPolicy,
        loadShards: loadShards,
      ),
    );
  }

  static Future<RitoReaderSession> _openWith({
    required RitoReaderGateway gateway,
    required RitoArtifactRequest request,
    required RitoArtifactFontCache? fontCache,
    required RitoArtifactImageCache? imageCache,
    required double imagePixelRatio,
    required RitoArtifactResourcePreparer? resourcePreparer,
    required RitoPinnedFontPolicy? pinnedFontPolicy,
    required Future<RitoArtifact> Function(RitoArtifactRequest request)
    openNative,
  }) async {
    if (!imagePixelRatio.isFinite || imagePixelRatio <= 0) {
      throw ArgumentError.value(
        imagePixelRatio,
        'imagePixelRatio',
        'must be positive',
      );
    }
    // Register pinned faces under their engine aliases before the first
    // artifact can paint: every run's family stack rides these aliases
    // ahead of the generic tail, so paint resolves to the same bytes
    // layout measures with.
    if (pinnedFontPolicy != null) {
      await (fontCache ?? RitoArtifactFontCache.shared).registerPinnedFaces(
        pinnedFontPolicy,
      );
    }
    // A layout that names no render ratio paints on this session's pixel
    // grid: every raster snap in the display list lands on the device
    // pixels the host draws at.
    request = _withSessionRenderRatio(request, imagePixelRatio);
    final artifact = await openNative(request);
    // Marker capabilities are unrelated to RitoReaderGateway, so an `is`
    // check cannot promote; the pattern binds the capable view instead.
    final resumedIdentity =
        artifact.requestId > request.requestId &&
        switch (gateway) {
          final RitoResumableExactSeekGateway exactGateway =>
            exactGateway.acceptsResumedExactSeekArtifact(
              request: request,
              artifact: artifact,
            ),
          _ => false,
        };
    if (artifact.sessionId != request.sessionId ||
        (artifact.requestId != request.requestId && !resumedIdentity)) {
      await gateway.dispose(sessionId: request.sessionId);
      throw StateError('Native artifact identity does not match its request.');
    }
    final session = RitoReaderSession._(
      gateway: gateway,
      firstArtifact: artifact,
      fontCache: fontCache ?? RitoArtifactFontCache.shared,
      imageCache: imageCache,
      imagePixelRatio: imagePixelRatio,
      resourcePreparer: resourcePreparer,
    );
    try {
      final prepared = await session._prepareInitialCandidate(artifact);
      session.firstArtifact = prepared;
      return session;
    } on Object {
      await session.dispose();
      rethrow;
    }
  }

  final RitoReaderGateway gateway;
  final int _sessionId;
  int _latestRequestId;

  /// The highest request ID [takeRequestId] has handed out: a call taken
  /// before an earlier one is sent still gets an ID of its own.
  int _takenRequestId;
  int? _visibleArtifactId;
  int? _visibleRequestId;
  final RitoArtifactFontCache _fontCache;
  final RitoArtifactImageCache? _imageCache;
  final double _imagePixelRatio;
  final RitoArtifactResourcePreparer? _resourcePreparer;
  final Set<int> _liveArtifacts;
  final Map<int, RitoArtifactImageLease> _imageLeases =
      <int, RitoArtifactImageLease>{};
  // Peeked neighbors keyed by (source artifact, direction). Records are
  // forgotten — never released — on staleness; the artifacts themselves
  // stay owned by the caller.
  final Map<({int fromArtifactId, String direction}), RitoPreparedArtifact>
  _peeked = <({int fromArtifactId, String direction}), RitoPreparedArtifact>{};
  // Artifacts published by [peekSpread] that [commitSpread] may still
  // make visible.
  final Set<int> _peekedSpreads = <int>{};
  late final RitoPreparedArtifact firstArtifact;
  _NavigationTicket? _activeNavigation;
  _NavigationTicket? _navigationTail;
  Future<void>? _disposeFuture;
  RitoNativeSessionInvalidatedException? _invalidation;
  Object? _terminalFailure;
  StackTrace? _terminalFailureStackTrace;
  bool _closing = false;
  bool _disposed = false;

  int get sessionId => _sessionId;

  /// Highest request ID consumed by this session, including the
  /// continuation calls needed to publish an adjacent turn and any
  /// substituted ID the gateway sent an open or seek under.
  int get latestRequestId => _latestRequestId;

  /// Native artifact currently committed as publication-visible.
  int get visibleArtifactId {
    final visible = _visibleArtifactId;
    if (visible == null) {
      throw StateError('Rito reader has no adopted visible artifact.');
    }
    return visible;
  }

  /// The request ID callers should use for the next seek, reflow, or turn.
  int get nextRequestId {
    final latest = math.max(_latestRequestId, _takenRequestId);
    if (latest >= _maxRequestId) {
      throw StateError('Rito reader request ID space is exhausted.');
    }
    return latest + 1;
  }

  /// [nextRequestId], held for the caller: the next call takes the one after
  /// it even before this one reaches the engine, so calls issued back to
  /// back never share an ID.
  int takeRequestId() {
    final requestId = nextRequestId;
    _takenRequestId = requestId;
    return requestId;
  }

  bool get isDisposed => _closing;

  Future<RitoPublication> readPublication() async {
    _requireOpen();
    late final RitoPublication publication;
    try {
      publication = await gateway.readPublication(sessionId: sessionId);
    } on RitoNativeSessionInvalidatedException catch (error, stackTrace) {
      return _failClosedAfterCleanupFailure(
        requestId: error.requestId,
        cleanupError: error,
        cleanupStackTrace: stackTrace,
      );
    }
    _requireOpen();
    if (publication.sessionId != sessionId) {
      return _failClosedAfterOwnershipFailure(
        requestId: _latestRequestId,
        failure: StateError(
          'Native publication identity does not match this session.',
        ),
        failureStackTrace: StackTrace.current,
      );
    }
    return publication;
  }

  /// Runs one host-scheduled publication-layout quantum: the publication
  /// is laid out by up to [maxPagesPerQuantum] more pages, and a candidate
  /// comes once it is laid out.
  ///
  /// Any returned artifact has completed font preparation and the configured
  /// resource-preparer hook. It is owned by this session, but remains invisible
  /// until [adoptBackground] succeeds. Call [releaseArtifact] if the candidate
  /// is no longer wanted.
  Future<RitoPreparedBackgroundAdvance> advanceBackground({
    required int maxPagesPerQuantum,
  }) async {
    _requireOpen();
    _requireForegroundIdle('Background work');
    if (maxPagesPerQuantum <= 0 || maxPagesPerQuantum > 0xffffffff) {
      throw ArgumentError.value(
        maxPagesPerQuantum,
        'maxPagesPerQuantum',
        'must be in 1..=0xffffffff',
      );
    }
    final expectedVisible = visibleArtifactId;
    late final RitoBackgroundAdvance advance;
    try {
      advance = await gateway.advanceBackground(
        request: RitoBackgroundRequest(
          sessionId: sessionId,
          expectedVisibleArtifactId: expectedVisible,
          maxPagesPerQuantum: maxPagesPerQuantum,
        ),
      );
    } on RitoNativeSessionInvalidatedException catch (error, stackTrace) {
      return _failClosedAfterCleanupFailure(
        requestId: error.requestId,
        cleanupError: error,
        cleanupStackTrace: stackTrace,
      );
    }
    _requireOpen();
    final candidate = advance.artifact;
    if (candidate != null) {
      _liveArtifacts.add(candidate.artifactId);
    }
    if (_activeNavigation != null ||
        _visibleArtifactId != expectedVisible ||
        advance.replacesArtifactId != expectedVisible ||
        advance.intentRequestId != _visibleRequestId) {
      if (candidate != null) {
        await _discardFailedArtifact(candidate);
      }
      throw StateError(
        'Background result no longer matches the visible foreground intent.',
      );
    }
    if (candidate == null) {
      return RitoPreparedBackgroundAdvance._(advance: advance);
    }
    try {
      final prepared = await _prepareOwnedArtifact(candidate);
      if (_activeNavigation != null || _visibleArtifactId != expectedVisible) {
        await _discardFailedArtifact(candidate);
        throw StateError(
          'Foreground navigation superseded the background candidate.',
        );
      }
      return RitoPreparedBackgroundAdvance._(
        advance: advance,
        artifact: prepared,
      );
    } on Object {
      await _discardFailedArtifact(candidate);
      rethrow;
    }
  }

  /// Commits a prepared background candidate with a visible-artifact CAS.
  Future<RitoBackgroundHandoffAck> adoptBackground(
    RitoPreparedBackgroundAdvance preparedAdvance,
  ) async {
    _requireOpen();
    final candidate = preparedAdvance.artifact;
    if (candidate == null) {
      throw ArgumentError('Background advance has no candidate artifact.');
    }
    if (preparedAdvance._consumed) {
      throw StateError('Background candidate has already been consumed.');
    }
    final artifact = candidate.artifact;
    if (artifact.sessionId != sessionId ||
        !_liveArtifacts.contains(artifact.artifactId)) {
      throw ArgumentError('Background candidate is not live in this session.');
    }
    if (artifact.artifactId == _visibleArtifactId) {
      throw StateError('Background candidate is already visible.');
    }
    preparedAdvance._consumed = true;
    if (_activeNavigation != null) {
      await _discardFailedArtifact(artifact);
      throw StateError(
        'Background adoption must yield to pending foreground navigation.',
      );
    }
    final expectedVisible = visibleArtifactId;
    final advance = preparedAdvance.advance;
    if (advance.replacesArtifactId != expectedVisible ||
        advance.intentRequestId != _visibleRequestId) {
      await _discardFailedArtifact(artifact);
      throw StateError(
        'Background candidate no longer matches the visible intent.',
      );
    }
    late final RitoBackgroundHandoffAck ack;
    try {
      ack = await gateway.adoptBackground(
        handoff: RitoBackgroundHandoff(
          sessionId: sessionId,
          expectedVisibleArtifactId: expectedVisible,
          candidateArtifactId: artifact.artifactId,
        ),
      );
    } on Object catch (error, stackTrace) {
      if (error is RitoNativeSessionInvalidatedException) {
        return _failClosedAfterCleanupFailure(
          requestId: error.requestId,
          cleanupError: error,
          cleanupStackTrace: stackTrace,
        );
      }
      await _discardFailedArtifact(artifact);
      rethrow;
    }
    if (ack.intentRequestId != advance.intentRequestId ||
        ack.replacedArtifactId != expectedVisible ||
        ack.visibleArtifactId != artifact.artifactId) {
      return _failClosedAfterOwnershipFailure(
        requestId: advance.intentRequestId,
        failure: StateError(
          'Native background adoption acknowledgement is inconsistent.',
        ),
        failureStackTrace: StackTrace.current,
      );
    }
    _visibleArtifactId = artifact.artifactId;
    _visibleRequestId = ack.intentRequestId;
    _peeked.clear();
    return ack;
  }

  Future<RitoPreparedArtifact> requestArtifact(
    RitoArtifactRequest request,
  ) async {
    _requireOpen();
    if (request.sessionId != sessionId) {
      throw ArgumentError('Request belongs to another Rito session.');
    }
    request = _withSessionRenderRatio(request, _imagePixelRatio);
    final navigation = _beginNavigation(request.requestId);
    try {
      final artifact = await gateway.requestArtifact(request: request);
      final resumedIdentity = _acceptsResumedExactSeek(request, artifact);
      if (artifact.sessionId != sessionId ||
          (artifact.requestId != request.requestId && !resumedIdentity)) {
        await _releaseRejectedArtifact(artifact);
        throw StateError(
          'Native artifact identity does not match its request.',
        );
      }
      _recordConsumedRequestId(artifact.requestId);
      return await _acceptAndPrepareNavigation(artifact, navigation);
    } on Object catch (error, stackTrace) {
      _syncConsumedExactSeekRequestId(request);
      if (error is RitoNativeSessionInvalidatedException) {
        return _failClosedAfterCleanupFailure(
          requestId: error.requestId,
          cleanupError: error,
          cleanupStackTrace: stackTrace,
        );
      }
      _throwTerminalFailureIfPresent();
      rethrow;
    } finally {
      _finishNavigation(navigation);
    }
  }

  /// Publishes the neighboring page as a fully prepared read-only
  /// artifact without changing the visible state — the peek/turn
  /// counterpart to [turn].
  ///
  /// A neighbor in another chapter is paginated on demand, so peeks
  /// normally succeed. Returns null at the book's terminal boundary
  /// (the UI falls back to its fade-in path). A returned artifact is
  /// live, has its fonts registered and its images on their way, counts
  /// against the session's live-artifact budget, and must be freed with
  /// [releaseArtifact]. A
  /// later [turn] in the same direction from the same page commits the
  /// peeked artifact directly (zero layout, pure visible swap).
  Future<RitoPreparedArtifact?> peek({
    required RitoPreparedArtifact from,
    required int requestId,
    required RitoAdjacentDirection direction,
  }) async {
    _requireOpen();
    if (from.sessionId != sessionId) {
      throw ArgumentError('Peek source belongs to another Rito session.');
    }
    if (!_liveArtifacts.contains(from.artifactId)) {
      throw ArgumentError('Peek source artifact is not live.');
    }
    final artifact = await gateway.peekAdjacent(
      request: RitoAdjacentRequest(
        sessionId: sessionId,
        requestId: requestId,
        fromArtifactId: from.artifactId,
        direction: direction,
      ),
    );
    _recordConsumedRequestId(requestId);
    if (artifact == null) {
      return null;
    }
    _liveArtifacts.add(artifact.artifactId);
    late final RitoPreparedArtifact prepared;
    try {
      prepared = await _prepareOwnedArtifact(artifact);
    } on Object {
      await _discardFailedArtifact(artifact);
      rethrow;
    }
    _peeked[(fromArtifactId: from.artifactId, direction: direction.name)] =
        prepared;
    return prepared;
  }

  /// Publishes the spread at [spreadIndex] of [from]'s revision as a
  /// fully prepared read-only artifact without changing the visible
  /// state. [revisionLayout] lists the revision's spreads; the revision
  /// is already laid out, so this costs what a peeked turn costs.
  ///
  /// Throws for a position outside the layout. The returned artifact is
  /// live, has its fonts registered and its images on their way, counts
  /// against the session's live-artifact budget, and must be freed with
  /// [releaseArtifact] unless [commitSpread] makes it the visible page.
  Future<RitoPreparedArtifact> peekSpread({
    required RitoPreparedArtifact from,
    required int requestId,
    required int spreadIndex,
  }) async {
    _requireOpen();
    if (from.sessionId != sessionId) {
      throw ArgumentError('Spread source belongs to another Rito session.');
    }
    if (!_liveArtifacts.contains(from.artifactId)) {
      throw ArgumentError('Spread source artifact is not live.');
    }
    final artifact = await gateway.peekSpread(
      request: RitoSpreadRequest(
        sessionId: sessionId,
        requestId: requestId,
        fromArtifactId: from.artifactId,
        spreadIndex: spreadIndex,
      ),
    );
    _recordConsumedRequestId(requestId);
    _liveArtifacts.add(artifact.artifactId);
    late final RitoPreparedArtifact prepared;
    try {
      prepared = await _prepareOwnedArtifact(artifact);
    } on Object {
      await _discardFailedArtifact(artifact);
      rethrow;
    }
    _peekedSpreads.add(prepared.artifactId);
    return prepared;
  }

  /// Makes [spread], published by [peekSpread], the visible page in place
  /// of [from] with a pure visible-artifact swap and zero layout work.
  ///
  /// [from] stays live so both can be animated; release it once it is no
  /// longer painted. Throws a [StateError] when [spread] did not come
  /// from [peekSpread], was released, or [from] is no longer the visible
  /// page — the caller then navigates from its current page instead.
  Future<RitoPreparedArtifact> commitSpread({
    required RitoPreparedArtifact from,
    required RitoPreparedArtifact spread,
  }) async {
    _requireOpen();
    if (!_peekedSpreads.contains(spread.artifactId) ||
        !_liveArtifacts.contains(spread.artifactId) ||
        _visibleArtifactId != from.artifactId ||
        _activeNavigation != null) {
      throw StateError('The spread is not committable over the visible page.');
    }
    final ack = await gateway.commitPeeked(
      handoff: RitoForegroundHandoff(
        sessionId: sessionId,
        expectedVisibleArtifactId: from.artifactId,
        candidateArtifactId: spread.artifactId,
      ),
      intentRequestId: spread.requestId,
    );
    _visibleArtifactId = ack.visibleArtifactId;
    _visibleRequestId = ack.intentRequestId;
    _peeked.clear();
    _peekedSpreads.remove(spread.artifactId);
    return spread;
  }

  /// Turns from an already-published artifact without re-seeking or rebuilding
  /// the current revision through `RITOREQ1`.
  ///
  /// The source remains live so callers can animate both artifacts. Release it
  /// explicitly only after the page-turn animation no longer paints it.
  Future<RitoPreparedArtifact> turn({
    required RitoPreparedArtifact from,
    required int requestId,
    required RitoAdjacentDirection direction,
  }) async {
    if (from.sessionId != sessionId) {
      throw ArgumentError('Adjacent source belongs to another Rito session.');
    }
    // The cache probe is synchronous so a miss enters the ordinary
    // navigation without yielding the event loop (background work must
    // not slip in between turn and its navigation ticket).
    if (_peeked.containsKey((
      fromArtifactId: from.artifactId,
      direction: direction.name,
    ))) {
      final fast = await _commitPeekedIfCurrent(from, direction);
      if (fast != null) {
        return fast;
      }
    }
    return requestAdjacent(
      RitoAdjacentRequest(
        sessionId: sessionId,
        requestId: requestId,
        fromArtifactId: from.artifactId,
        direction: direction,
      ),
    );
  }

  /// Peek → turn fast path: when the target page was already peeked
  /// from this source, commit it with a pure visible-artifact swap and
  /// zero layout work. On any staleness the peek record is dropped and
  /// the caller falls back to the ordinary turn.
  Future<RitoPreparedArtifact?> _commitPeekedIfCurrent(
    RitoPreparedArtifact from,
    RitoAdjacentDirection direction,
  ) async {
    final key = (fromArtifactId: from.artifactId, direction: direction.name);
    final peeked = _peeked[key];
    if (peeked == null) {
      return null;
    }
    if (!_liveArtifacts.contains(peeked.artifactId) ||
        _visibleArtifactId != from.artifactId ||
        _activeNavigation != null) {
      _peeked.remove(key);
      return null;
    }
    _requireOpen();
    try {
      final ack = await gateway.commitPeeked(
        handoff: RitoForegroundHandoff(
          sessionId: sessionId,
          expectedVisibleArtifactId: from.artifactId,
          candidateArtifactId: peeked.artifactId,
        ),
        intentRequestId: peeked.requestId,
      );
      _visibleArtifactId = ack.visibleArtifactId;
      _visibleRequestId = ack.intentRequestId;
      _peeked.clear();
      return peeked;
    } on RitoNativeSessionInvalidatedException {
      rethrow;
    } on Object {
      // Stale CAS or any other rejection: forget the record and let the
      // ordinary turn resolve the navigation.
      _peeked.remove(key);
      return null;
    }
  }

  Future<RitoPreparedArtifact> requestAdjacent(
    RitoAdjacentRequest request,
  ) async {
    _requireOpen();
    if (request.sessionId != sessionId) {
      throw ArgumentError('Adjacent request belongs to another Rito session.');
    }
    if (!_liveArtifacts.contains(request.fromArtifactId)) {
      throw ArgumentError('Adjacent source artifact is not live.');
    }
    if (request.requestId <= 0 || request.requestId > _maxRequestId) {
      throw ArgumentError('Adjacent request ID must be non-zero.');
    }
    final navigation = _beginNavigation(request.requestId);
    try {
      final artifact = await gateway.requestAdjacent(request: request);
      final resumedIdentity = _acceptsResumedAdjacent(request, artifact);
      if (artifact.sessionId != sessionId ||
          (artifact.requestId != request.requestId && !resumedIdentity)) {
        await _releaseRejectedArtifact(artifact);
        throw StateError(
          'Native artifact identity does not match its request.',
        );
      }
      _recordConsumedRequestId(artifact.requestId);
      return await _acceptAndPrepareNavigation(artifact, navigation);
    } on Object catch (error, stackTrace) {
      _syncConsumedAdjacentRequestId(request);
      if (error is RitoNativeSessionInvalidatedException) {
        return _failClosedAfterCleanupFailure(
          requestId: error.requestId,
          cleanupError: error,
          cleanupStackTrace: stackTrace,
        );
      }
      _throwTerminalFailureIfPresent();
      rethrow;
    } finally {
      _finishNavigation(navigation);
    }
  }

  Future<RitoResource> readResource(
    RitoPreparedArtifact prepared,
    RitoResourceRef reference,
  ) {
    return _readOwnedResource(prepared.artifact, reference);
  }

  /// Rejects an artifact this session cannot serve, telling the two
  /// reasons apart.
  ///
  /// An artifact from another session is a host mistake and stays an
  /// [ArgumentError]. An artifact of *this* session that is no longer
  /// live was superseded — background adoption swapping the visible
  /// page is the ordinary way it happens — so it raises
  /// [RitoArtifactNotLiveException], which a host can catch and reissue
  /// against its current artifact instead of surfacing as a failure.
  void _requireLiveArtifact(RitoArtifact artifact) {
    if (artifact.sessionId != sessionId) {
      throw ArgumentError(
        'Artifact ${artifact.artifactId} belongs to session '
        '${artifact.sessionId}, not $sessionId.',
      );
    }
    if (!_liveArtifacts.contains(artifact.artifactId)) {
      throw RitoArtifactNotLiveException(
        sessionId: sessionId,
        artifactId: artifact.artifactId,
      );
    }
  }

  /// Searches the book from [prepared].
  ///
  /// Scope follows the revision behind the artifact: from a
  /// chapter-local artifact the search covers that chapter's pages; from
  /// a publication artifact, handed off by the background pump, it covers
  /// the whole book. Hits
  /// carry positions [textRangeGeometry] consumes and, where the layout
  /// kept source identity, a durable [RitoLocator] to store instead of
  /// a page number.
  Future<RitoSearchResponse> search(
    RitoPreparedArtifact prepared,
    String query, {
    bool caseSensitive = false,
    bool wholeWord = false,
    int limit = 0,
  }) async {
    _requireOpen();
    final artifact = prepared.artifact;
    _requireLiveArtifact(artifact);
    if (query.isEmpty) {
      throw ArgumentError.value(query, 'query', 'must not be empty');
    }
    if (limit < 0) {
      throw ArgumentError.value(limit, 'limit', 'must not be negative');
    }
    late final RitoSearchResponse response;
    try {
      response = await gateway.search(
        request: RitoSearchRequest(
          sessionId: sessionId,
          artifactId: artifact.artifactId,
          query: query,
          caseSensitive: caseSensitive,
          wholeWord: wholeWord,
          limit: limit,
        ),
      );
    } on RitoNativeSessionInvalidatedException catch (error, stackTrace) {
      return _failClosedAfterCleanupFailure(
        requestId: error.requestId,
        cleanupError: error,
        cleanupStackTrace: stackTrace,
      );
    }
    _requireOpen();
    if (response.artifactId != artifact.artifactId || response.query != query) {
      throw StateError('Search ownership does not match its artifact.');
    }
    return response;
  }

  /// Projects a durable source range onto the pages [prepared] draws,
  /// for painting a stored annotation.
  ///
  /// [href] and [range] are what a host persists: the manifest href and
  /// the source-tree node paths plus UTF-16 offsets a highlight was
  /// taken at. The engine owns the projection because a run's mapping
  /// back to its source node is piecewise — collapsed whitespace leaves
  /// gaps, and a run split at a space shares its seam offset with the
  /// next run — so it cannot be rebuilt from [RitoPageRecords.hits]. It also
  /// checks the text it landed on against the range's own source text,
  /// so an anchor whose text has changed reports
  /// [RitoExactSourceRangeStatus.unavailable] instead of painting over
  /// unrelated words.
  ///
  /// The rects share the artifact's display-list space, so they paint
  /// straight onto the surface the page was drawn on, and cover only
  /// the pages this artifact draws. A range that resolved elsewhere
  /// comes back resolved with no rects and
  /// [RitoExactSourceRangeResolution.firstPageIndex] set: navigate
  /// there and ask again. With [everyPage] the rects of every page the
  /// range covers come back, each in the display-list space of the
  /// spread that draws its page — keep only the pages a surface shows
  /// before painting them onto it.
  Future<RitoExactSourceRangeResolution> exactSourceRange(
    RitoPreparedArtifact prepared, {
    required String href,
    required RitoSourceRange range,
    bool everyPage = false,
  }) async {
    _requireOpen();
    final artifact = prepared.artifact;
    _requireLiveArtifact(artifact);
    if (href.isEmpty) {
      throw ArgumentError.value(href, 'href', 'must not be empty');
    }
    late final RitoExactSourceRangeResolution resolution;
    try {
      resolution = await gateway.exactSourceRange(
        request: RitoExactSourceRangeRequest(
          sessionId: sessionId,
          artifactId: artifact.artifactId,
          href: href,
          range: range,
          everyPage: everyPage,
        ),
      );
    } on RitoNativeSessionInvalidatedException catch (error, stackTrace) {
      return _failClosedAfterCleanupFailure(
        requestId: error.requestId,
        cleanupError: error,
        cleanupStackTrace: stackTrace,
      );
    }
    _requireOpen();
    if (resolution.artifactId != artifact.artifactId) {
      throw StateError(
        'Exact source range ownership does not match its artifact.',
      );
    }
    return resolution;
  }

  /// Resolves a caret, a range or a caret movement against [prepared].
  ///
  /// These are the five queries a browser reader runs — [RitoCaretQuery],
  /// [RitoRangeQuery], [RitoRangeToPointQuery], [RitoRangeFromPointsQuery]
  /// and [RitoMovementQuery] — answered by the same engine code, so a
  /// selection behaves the same on every host: word boundaries come from
  /// the engine's segmenter, character drags snap to shaped cluster edges.
  /// Points and geometry are in the artifact's display-list space, the
  /// space [RitoHitEntry.bounds] uses. A [RitoCaretAddress] names the
  /// revision behind the artifact it came from; pass it back only with
  /// artifacts of that revision. A point must lie on a page [prepared]
  /// draws, and rects and caret geometry cover those pages only; with
  /// [everyPage] both reach any page of the revision, each in the
  /// display-list space of the spread that draws it.
  Future<RitoTextInteractionResult> textInteraction(
    RitoPreparedArtifact prepared,
    RitoTextInteractionQuery query, {
    bool everyPage = false,
  }) async {
    _requireOpen();
    final artifact = prepared.artifact;
    _requireLiveArtifact(artifact);
    late final RitoTextInteractionResponse response;
    try {
      response = await gateway.textInteraction(
        request: RitoTextInteractionRequest(
          sessionId: sessionId,
          artifactId: artifact.artifactId,
          query: query,
          everyPage: everyPage,
        ),
      );
    } on RitoNativeSessionInvalidatedException catch (error, stackTrace) {
      return _failClosedAfterCleanupFailure(
        requestId: error.requestId,
        cleanupError: error,
        cleanupStackTrace: stackTrace,
      );
    }
    _requireOpen();
    if (response.artifactId != artifact.artifactId) {
      throw StateError(
        'Text interaction ownership does not match its artifact.',
      );
    }
    return response.result;
  }

  /// Builds the annotation target for a source range, normally a
  /// selection's [RitoTextSelection.sourceStart] and
  /// [RitoTextSelection.sourceEnd].
  ///
  /// The target is the engine's canonical JSON ([RitoAnnotationTarget.json]),
  /// the same bytes a browser host stores for the same range: persist it
  /// as it is.
  Future<RitoAnnotationTarget> createAnnotationTarget({
    required String href,
    required RitoSourceRange range,
  }) async {
    if (href.isEmpty) {
      throw ArgumentError.value(href, 'href', 'must not be empty');
    }
    final response = await _annotation(
      RitoCreateAnnotationQuery(href: href, range: range),
    );
    final target = response.target;
    if (target == null) {
      throw StateError('A created annotation target carries no target.');
    }
    return target;
  }

  /// Finds a stored annotation target in the publication as it is now.
  /// [targetJson] is the [RitoAnnotationTarget.json] the host persisted.
  ///
  /// The engine tries the source range (checked against its quote), then
  /// the quote with the best-matching context, then the stored offsets,
  /// then the length-scaled position, and returns the target re-anchored
  /// where it landed — project that through [exactSourceRange] to paint
  /// it. An orphaned response carries no target.
  Future<RitoAnnotationResponse> resolveAnnotationTarget(String targetJson) {
    if (targetJson.isEmpty) {
      throw ArgumentError.value(targetJson, 'targetJson', 'must not be empty');
    }
    return _annotation(RitoResolveAnnotationQuery(targetJson));
  }

  Future<RitoAnnotationResponse> _annotation(RitoAnnotationQuery query) async {
    _requireOpen();
    late final RitoAnnotationResponse response;
    try {
      response = await gateway.annotation(
        request: RitoAnnotationRequest(sessionId: sessionId, query: query),
      );
    } on RitoNativeSessionInvalidatedException catch (error, stackTrace) {
      return _failClosedAfterCleanupFailure(
        requestId: error.requestId,
        cleanupError: error,
        cleanupStackTrace: stackTrace,
      );
    }
    _requireOpen();
    return response;
  }

  /// The TOC entry (its `tocId`) a page of [prepared]'s revision reads
  /// under: the last entry, in TOC order, whose target sits at or before
  /// the page. Null when no entry precedes it.
  Future<int?> tocEntryAtPage(
    RitoPreparedArtifact prepared,
    int pageIndex,
  ) async {
    final artifact = prepared.artifact;
    _requireLiveArtifact(artifact);
    final result = await _navigation(
      RitoTocEntryAtPageQuery(
        artifactId: artifact.artifactId,
        pageIndex: pageIndex,
      ),
    );
    return (result as RitoTocEntryResult).tocId;
  }

  /// The TOC entry (its `tocId`) a source position reads under, decided on
  /// the source alone — the chapter of a stored highlight or bookmark.
  Future<int?> tocEntryAtPosition({
    required String href,
    required RitoSourcePoint point,
  }) async {
    final result = await _navigation(
      RitoTocEntryAtPositionQuery(href: href, point: point),
    );
    return (result as RitoTocEntryResult).tocId;
  }

  /// Where a stored locator lands in [prepared]'s revision: the page, and
  /// whether [prepared] draws it — the check for "is this bookmark on the
  /// current page".
  Future<RitoLocation> locate(
    RitoPreparedArtifact prepared,
    RitoLocator locator,
  ) async {
    final artifact = prepared.artifact;
    _requireLiveArtifact(artifact);
    final result = await _navigation(
      RitoLocateQuery(artifactId: artifact.artifactId, locator: locator),
    );
    return (result as RitoLocationResult).location;
  }

  /// The page table of [prepared]'s revision: its spreads, the pages of
  /// each chapter it lays out, and where its TOC entries land.
  ///
  /// A page shown from a fresh request is laid out with its chapter
  /// alone, so the table covers that chapter and counts pages from zero;
  /// once the whole book is adopted the table covers the book and its
  /// pages are book pages. [peekSpread] reaches any spread it lists.
  ///
  /// A chapter is laid out only as far as the reader has needed it; with
  /// [whole] it is laid out to its end first, and without it the table
  /// holds the pages laid out so far ([RitoRevisionLayout.complete]).
  Future<RitoRevisionLayout> revisionLayout(
    RitoPreparedArtifact prepared, {
    bool whole = true,
  }) async {
    final artifact = prepared.artifact;
    _requireLiveArtifact(artifact);
    final result = await _navigation(
      RitoLayoutQuery(artifactId: artifact.artifactId, whole: whole),
    );
    return (result as RitoLayoutResult).layout;
  }

  /// -1, 0 or 1 as the first source position reads before, at or after
  /// the second — the direction to animate a jump in.
  Future<int> compareSourcePositions({
    required String firstHref,
    required RitoSourcePoint first,
    required String secondHref,
    required RitoSourcePoint second,
  }) async {
    final result = await _navigation(
      RitoCompareQuery(
        firstHref: firstHref,
        first: first,
        secondHref: secondHref,
        second: second,
      ),
    );
    return (result as RitoOrderResult).order;
  }

  Future<RitoNavigationResult> _navigation(RitoNavigationQuery query) async {
    _requireOpen();
    late final RitoNavigationResult result;
    try {
      result = await gateway.navigation(
        request: RitoNavigationRequest(sessionId: sessionId, query: query),
      );
    } on RitoNativeSessionInvalidatedException catch (error, stackTrace) {
      return _failClosedAfterCleanupFailure(
        requestId: error.requestId,
        cleanupError: error,
        cleanupStackTrace: stackTrace,
      );
    }
    _requireOpen();
    return result;
  }

  /// Resolves where a text range sits on one of [prepared]'s pages.
  ///
  /// [pageIndex] is one the artifact published
  /// ([RitoPage.pageIndex]) and the positions are the ones its
  /// [RitoPageRecords.textRuns] describe, so a highlight anchors to source
  /// text rather than to remembered pixels. The returned rects share
  /// the artifact's display-list space, so they paint straight onto the
  /// surface the page was drawn on.
  Future<RitoTextRangeGeometry> textRangeGeometry(
    RitoPreparedArtifact prepared, {
    required int pageIndex,
    required RitoTextPosition start,
    required RitoTextPosition end,
  }) async {
    _requireOpen();
    final artifact = prepared.artifact;
    _requireLiveArtifact(artifact);
    if (!artifact.pages.any((page) => page.pageIndex == pageIndex)) {
      throw ArgumentError.value(
        pageIndex,
        'pageIndex',
        'is not published by this artifact',
      );
    }
    late final RitoTextRangeGeometry geometry;
    try {
      geometry = await gateway.textRangeGeometry(
        request: RitoTextRangeRequest(
          sessionId: sessionId,
          artifactId: artifact.artifactId,
          pageIndex: pageIndex,
          start: start,
          end: end,
        ),
      );
    } on RitoNativeSessionInvalidatedException catch (error, stackTrace) {
      return _failClosedAfterCleanupFailure(
        requestId: error.requestId,
        cleanupError: error,
        cleanupStackTrace: stackTrace,
      );
    }
    _requireOpen();
    if (geometry.artifactId != artifact.artifactId ||
        geometry.pageIndex != pageIndex) {
      throw StateError('Text geometry ownership does not match its artifact.');
    }
    return geometry;
  }

  /// What page [pageIndex] of [prepared] holds for a host: its interaction
  /// targets, semantic outline, text and text runs. An artifact carries
  /// only its pages' index and size; the engine builds these when a host
  /// first asks, the way a browser hit-tests the fragments it painted when
  /// a pointer arrives. Hit-test a tap with [RitoHitResolver] over the
  /// records of the pages it may land on.
  Future<RitoPageRecords> readPage(
    RitoPreparedArtifact prepared,
    int pageIndex,
  ) async {
    _requireOpen();
    final artifact = prepared.artifact;
    _requireLiveArtifact(artifact);
    if (!artifact.pages.any((page) => page.pageIndex == pageIndex)) {
      throw ArgumentError.value(
        pageIndex,
        'pageIndex',
        'is not a page of the artifact',
      );
    }
    late final RitoPageRecords records;
    try {
      records = await gateway.readPage(
        sessionId: sessionId,
        artifactId: artifact.artifactId,
        pageIndex: pageIndex,
      );
    } on RitoNativeSessionInvalidatedException catch (error, stackTrace) {
      return _failClosedAfterCleanupFailure(
        requestId: error.requestId,
        cleanupError: error,
        cleanupStackTrace: stackTrace,
      );
    }
    _requireOpen();
    if (records.artifactId != artifact.artifactId ||
        records.pageIndex != pageIndex) {
      throw StateError('Page records ownership does not match the artifact.');
    }
    return records;
  }

  /// Reads the footnote definition a hit referenced.
  ///
  /// [key] is [RitoHitEntry.footnoteKey] verbatim — it is already the
  /// engine's canonical form, so a host must not normalize the link
  /// href itself. A hit whose `footnotePending` is true has a valid key
  /// whose definition is not indexed yet: this throws
  /// [RitoNativeException] with status 6 until background indexing
  /// reaches it, so a popup can show a loading state and retry rather
  /// than treating the note as missing.
  Future<RitoFootnote> readFootnote(
    RitoPreparedArtifact prepared,
    String key,
  ) async {
    _requireOpen();
    final artifact = prepared.artifact;
    _requireLiveArtifact(artifact);
    if (key.isEmpty) {
      throw ArgumentError.value(key, 'key', 'must not be empty');
    }
    late final RitoFootnote footnote;
    try {
      footnote = await gateway.readFootnote(
        sessionId: sessionId,
        artifactId: artifact.artifactId,
        key: key,
      );
    } on RitoNativeSessionInvalidatedException catch (error, stackTrace) {
      return _failClosedAfterCleanupFailure(
        requestId: error.requestId,
        cleanupError: error,
        cleanupStackTrace: stackTrace,
      );
    }
    _requireOpen();
    if (footnote.artifactId != artifact.artifactId || footnote.key != key) {
      throw StateError('Footnote ownership does not match its artifact.');
    }
    return footnote;
  }

  /// Every family a `font-family` list can name in this publication: the
  /// host's faces by the family their name tables declare, then the
  /// publication's own `@font-face` families. Build a font picker from it.
  Future<RitoFontCatalog> fontCatalog() {
    _requireOpen();
    return _fontGateway.fontCatalog(sessionId: sessionId);
  }

  /// The names in a CSS `font-family` list no family in [fontCatalog]
  /// answers to. Layout skips such a name the way a browser skips an
  /// uninstalled font; check a reader's choice with this before applying
  /// it, so a typo is reported instead of silently ignored.
  Future<List<String>> unresolvedFontFamilies(String familyList) {
    _requireOpen();
    return _fontGateway.unresolvedFontFamilies(
      sessionId: sessionId,
      familyList: familyList,
    );
  }

  /// Adds host faces (a system font, one the reader imported) after the
  /// ones the session opened with, and registers them for paint. A face
  /// may share its role and language with another; it is named by its
  /// family in a `font-family` list, and joins the faces of its generic
  /// role behind those already there, so a generic reaches it for text
  /// the earlier faces do not cover. Pages already shown keep their
  /// layout; the next request lays out with the new faces.
  Future<void> addFontFaces(List<RitoPinnedFontFace> faces) async {
    _requireOpen();
    if (faces.isEmpty) {
      return;
    }
    await _fontGateway.addHostFontFaces(sessionId: sessionId, faces: faces);
    await _fontCache.registerPinnedFaces(RitoPinnedFontPolicy(faces: faces));
  }

  /// Removes host faces by SHA-256 ([RitoFontFamilyFace.sha256]); at least
  /// one face must remain. The next request lays out without them.
  Future<void> removeFontFaces(List<String> sha256s) {
    _requireOpen();
    return _fontGateway.removeHostFontFaces(
      sessionId: sessionId,
      sha256s: sha256s,
    );
  }

  /// Marks publication faces this host could not load, by the family an
  /// artifact lists them under ([RitoFontRef.family]). A run is measured
  /// with the face it is shaped with, so a face painted with another must
  /// not shape: the next request lays out without them. Artifacts already
  /// published keep their layout, and a mark lasts for the session.
  Future<void> markFontFamiliesUnavailable(List<String> families) {
    _requireOpen();
    if (families.isEmpty) {
      return Future<void>.value();
    }
    return _fontGateway.markFontFamiliesUnavailable(
      sessionId: sessionId,
      families: families,
    );
  }

  RitoFontGateway get _fontGateway => switch (gateway) {
    final RitoFontGateway fonts => fonts,
    _ => throw UnsupportedError('this gateway does not expose session fonts'),
  };

  /// An image read for the image cache: a failure that can pass (the host
  /// could not load the image's shard) is marked so the cache reads the
  /// image again; one the engine or this session refused is final.
  Future<RitoResource> _readImageResource(
    RitoArtifact artifact,
    RitoResourceRef reference,
  ) async {
    try {
      return await _readOwnedResource(artifact, reference);
    } on RitoNativeException catch (error) {
      if (error.status == ritoNativeStatusResourcePending) {
        throw RitoTransientResourceFailure(error);
      }
      rethrow;
    } on Object catch (error) {
      if (error is ArgumentError ||
          error is StateError ||
          error is RitoArtifactNotLiveException ||
          error is RitoNativeSessionInvalidatedException) {
        rethrow;
      }
      throw RitoTransientResourceFailure(error);
    }
  }

  Future<RitoResource> _readOwnedResource(
    RitoArtifact artifact,
    RitoResourceRef reference,
  ) async {
    _requireOpen();
    _requireLiveArtifact(artifact);
    if (!artifact.resources.any(
      (item) => item.kind == reference.kind && item.href == reference.href,
    )) {
      throw ArgumentError('Resource is not referenced by the artifact.');
    }
    late final RitoResource resource;
    try {
      resource = await gateway.readResource(
        sessionId: sessionId,
        artifactId: artifact.artifactId,
        kind: reference.kind,
        href: reference.href,
      );
    } on RitoNativeSessionInvalidatedException catch (error, stackTrace) {
      return _failClosedAfterCleanupFailure(
        requestId: error.requestId,
        cleanupError: error,
        cleanupStackTrace: stackTrace,
      );
    }
    _requireOpen();
    if (resource.artifactId != artifact.artifactId ||
        resource.kind != reference.kind ||
        resource.href != reference.href) {
      throw StateError('Resource ownership does not match its artifact.');
    }
    return resource;
  }

  /// Lets go of a page the host no longer shows. A session that is closing,
  /// or has closed, let go of every page itself: there is nothing left to
  /// release, and nothing wrong with asking. One that failed says so.
  Future<void> releaseArtifact(RitoPreparedArtifact prepared) async {
    if (_closing) {
      _throwTerminalFailureIfPresent();
      return;
    }
    final artifact = prepared.artifact;
    if (artifact.sessionId != sessionId) {
      throw ArgumentError('Artifact belongs to another Rito session.');
    }
    if (artifact.artifactId == _visibleArtifactId) {
      throw StateError(
        'The visible artifact must remain live until a replacement is adopted.',
      );
    }
    if (!_liveArtifacts.remove(artifact.artifactId)) {
      return;
    }
    _peeked.removeWhere(
      (key, value) =>
          value.artifactId == artifact.artifactId ||
          key.fromArtifactId == artifact.artifactId,
    );
    _peekedSpreads.remove(artifact.artifactId);
    try {
      await gateway.releaseArtifact(
        sessionId: sessionId,
        artifactId: artifact.artifactId,
      );
    } on RitoNativeSessionInvalidatedException catch (error, stackTrace) {
      await _failClosedAfterCleanupFailure(
        requestId: error.requestId,
        cleanupError: error,
        cleanupStackTrace: stackTrace,
      );
    } on Object {
      if (!_closing) {
        _liveArtifacts.add(artifact.artifactId);
      }
      rethrow;
    }
    try {
      _releaseImageLease(artifact.artifactId);
    } on Object catch (error, stackTrace) {
      await _failClosedAfterCleanupFailure(
        requestId: artifact.requestId,
        cleanupError: error,
        cleanupStackTrace: stackTrace,
      );
    }
  }

  Future<void> dispose() {
    final existing = _disposeFuture;
    if (existing != null) {
      return existing;
    }
    _closing = true;
    _activeNavigation?.markSuperseded();
    _activeNavigation = null;
    final future = _runDispose();
    _disposeFuture = future;
    return future;
  }

  Future<void> _runDispose() async {
    Object? imageFailure;
    StackTrace? imageStackTrace;
    try {
      _releaseAllImageLeases();
    } on Object catch (error, stackTrace) {
      imageFailure = error;
      imageStackTrace = stackTrace;
    }
    Object? nativeFailure;
    StackTrace? nativeStackTrace;
    try {
      await gateway.dispose(sessionId: sessionId);
    } on Object catch (error, stackTrace) {
      nativeFailure = error;
      nativeStackTrace = stackTrace;
    }
    _disposed = true;
    _liveArtifacts.clear();
    _visibleArtifactId = null;
    _visibleRequestId = null;
    if (nativeFailure != null) {
      final failure = imageFailure == null
          ? nativeFailure
          : _NativeAndImageDisposeFailure(nativeFailure, imageFailure);
      _terminalFailure ??= failure;
      _terminalFailureStackTrace ??= nativeStackTrace;
      Error.throwWithStackTrace(failure, nativeStackTrace!);
    }
    if (imageFailure != null) {
      _terminalFailure ??= imageFailure;
      _terminalFailureStackTrace ??= imageStackTrace;
      Error.throwWithStackTrace(imageFailure, imageStackTrace!);
    }
  }

  void _releaseImageLease(int artifactId) {
    _imageLeases.remove(artifactId)?.release();
  }

  void _releaseAllImageLeases() {
    final leases = _imageLeases.values.toList(growable: false);
    _imageLeases.clear();
    Object? firstError;
    StackTrace? firstStackTrace;
    for (final lease in leases) {
      try {
        lease.release();
      } on Object catch (error, stackTrace) {
        firstError ??= error;
        firstStackTrace ??= stackTrace;
      }
    }
    if (firstError != null) {
      Error.throwWithStackTrace(firstError, firstStackTrace!);
    }
  }

  void _requireOpen() {
    if (!_closing) {
      return;
    }
    _throwTerminalFailureIfPresent();
    if (_disposed) {
      throw StateError('Rito reader session is disposed.');
    }
    throw StateError('Rito reader session is closing.');
  }

  void _throwTerminalFailureIfPresent() {
    final failure = _terminalFailure;
    if (failure != null) {
      Error.throwWithStackTrace(
        failure,
        _terminalFailureStackTrace ?? StackTrace.current,
      );
    }
  }

  void _requireForegroundIdle(String operation) {
    if (_activeNavigation != null) {
      throw StateError('$operation must yield to foreground navigation.');
    }
  }

  Future<void> _releaseRejectedArtifact(RitoArtifact artifact) async {
    try {
      await gateway.releaseArtifact(
        sessionId: sessionId,
        artifactId: artifact.artifactId,
      );
      _releaseImageLease(artifact.artifactId);
    } on Object catch (error, stackTrace) {
      await _failClosedAfterCleanupFailure(
        requestId: artifact.requestId,
        cleanupError: error,
        cleanupStackTrace: stackTrace,
      );
    }
  }

  bool _acceptsResumedExactSeek(
    RitoArtifactRequest request,
    RitoArtifact artifact,
  ) {
    if (gateway case final RitoResumableExactSeekGateway exactGateway) {
      return artifact.requestId > request.requestId &&
          exactGateway.acceptsResumedExactSeekArtifact(
            request: request,
            artifact: artifact,
          );
    }
    return false;
  }

  void _syncConsumedExactSeekRequestId(RitoArtifactRequest request) {
    if (gateway case final RitoResumableExactSeekGateway exactGateway) {
      final consumed = exactGateway.latestRequestIdForExactSeek(
        request: request,
      );
      if (consumed != null && consumed <= _maxRequestId) {
        _recordConsumedRequestId(consumed);
      }
    }
  }

  bool _acceptsResumedAdjacent(
    RitoAdjacentRequest request,
    RitoArtifact artifact,
  ) {
    if (gateway case final RitoResumableAdjacentGateway adjacentGateway) {
      return artifact.requestId > request.requestId &&
          adjacentGateway.acceptsResumedAdjacentArtifact(
            request: request,
            artifact: artifact,
          );
    }
    return false;
  }

  void _syncConsumedAdjacentRequestId(RitoAdjacentRequest request) {
    if (gateway case final RitoResumableAdjacentGateway adjacentGateway) {
      final consumed = adjacentGateway.latestRequestIdForAdjacent(
        request: request,
      );
      if (consumed != null && consumed <= _maxRequestId) {
        _recordConsumedRequestId(consumed);
      }
    }
  }

  void _recordConsumedRequestId(int requestId) {
    if (requestId > _latestRequestId) {
      _latestRequestId = requestId;
    }
  }

  _NavigationTicket _beginNavigation(int requestId) {
    if (requestId <= _latestRequestId || requestId > _maxRequestId) {
      throw ArgumentError(
        'Request ID must be greater than $_latestRequestId and remain within '
        'the positive signed 64-bit range.',
      );
    }
    _latestRequestId = requestId;
    _activeNavigation?.markSuperseded(replacementRequestId: requestId);
    final navigation = _NavigationTicket(
      sessionId: sessionId,
      requestId: requestId,
      priorSettlement: _navigationTail?.settlement ?? Future<void>.value(),
    );
    _activeNavigation = navigation;
    _navigationTail = navigation;
    unawaited(
      navigation.settlement.whenComplete(() {
        if (identical(_navigationTail, navigation)) {
          _navigationTail = null;
        }
      }),
    );
    return navigation;
  }

  void _finishNavigation(_NavigationTicket navigation) {
    if (identical(_activeNavigation, navigation)) {
      _activeNavigation = null;
    }
    navigation.complete();
  }

  Future<RitoPreparedArtifact> _acceptAndPrepareNavigation(
    RitoArtifact artifact,
    _NavigationTicket navigation,
  ) async {
    if (navigation.isSuperseded) {
      await _releaseSupersededArtifact(artifact);
      _throwTerminalFailureIfPresent();
      throw navigation.exception;
    }
    _requireOpen();
    _liveArtifacts.add(artifact.artifactId);
    late final RitoPreparedArtifact prepared;
    try {
      prepared = await _prepareOwnedArtifact(artifact);
    } on Object {
      if (navigation.isSuperseded) {
        await _discardSupersededArtifact(artifact);
      } else {
        await _discardFailedArtifact(artifact);
      }
      _throwTerminalFailureIfPresent();
      rethrow;
    }
    await navigation.priorSettlement;
    _requireOpen();
    if (navigation.isSuperseded) {
      await _discardSupersededArtifact(artifact);
      throw navigation.exception;
    }
    final expectedVisible = _visibleArtifactId;
    if (expectedVisible == null) {
      return _failClosedAfterOwnershipFailure(
        requestId: artifact.requestId,
        failure: StateError('Reader session lost its visible artifact.'),
        failureStackTrace: StackTrace.current,
      );
    }
    late final RitoForegroundHandoffAck ack;
    try {
      ack = await gateway.adoptForeground(
        handoff: RitoForegroundHandoff(
          sessionId: sessionId,
          expectedVisibleArtifactId: expectedVisible,
          candidateArtifactId: artifact.artifactId,
        ),
      );
    } on Object catch (error, stackTrace) {
      if (error is RitoNativeSessionInvalidatedException) {
        return _failClosedAfterCleanupFailure(
          requestId: error.requestId,
          cleanupError: error,
          cleanupStackTrace: stackTrace,
        );
      }
      await _discardFailedArtifact(artifact);
      _throwTerminalFailureIfPresent();
      rethrow;
    }
    if (!_foregroundAckMatches(
      ack,
      artifact: artifact,
      expectedVisibleArtifactId: expectedVisible,
    )) {
      return _failClosedAfterOwnershipFailure(
        requestId: artifact.requestId,
        failure: StateError(
          'Native foreground adoption acknowledgement is inconsistent.',
        ),
        failureStackTrace: StackTrace.current,
      );
    }
    _visibleArtifactId = artifact.artifactId;
    _visibleRequestId = ack.intentRequestId;
    _peeked.clear();
    return prepared;
  }

  Future<RitoPreparedArtifact> _prepareInitialCandidate(
    RitoArtifact artifact,
  ) async {
    late final RitoPreparedArtifact prepared;
    try {
      prepared = await _prepareOwnedArtifact(artifact);
    } on Object catch (error, stackTrace) {
      if (error is RitoNativeSessionInvalidatedException) {
        return _failClosedAfterCleanupFailure(
          requestId: error.requestId,
          cleanupError: error,
          cleanupStackTrace: stackTrace,
        );
      }
      await _discardFailedArtifact(artifact);
      rethrow;
    }
    late final RitoForegroundHandoffAck ack;
    try {
      ack = await gateway.adoptForeground(
        handoff: RitoForegroundHandoff(
          sessionId: sessionId,
          candidateArtifactId: artifact.artifactId,
        ),
      );
    } on Object catch (error, stackTrace) {
      if (error is RitoNativeSessionInvalidatedException) {
        return _failClosedAfterCleanupFailure(
          requestId: error.requestId,
          cleanupError: error,
          cleanupStackTrace: stackTrace,
        );
      }
      await _discardFailedArtifact(artifact);
      rethrow;
    }
    if (!_foregroundAckMatches(
      ack,
      artifact: artifact,
      expectedVisibleArtifactId: null,
    )) {
      return _failClosedAfterOwnershipFailure(
        requestId: artifact.requestId,
        failure: StateError(
          'Native initial foreground acknowledgement is inconsistent.',
        ),
        failureStackTrace: StackTrace.current,
      );
    }
    _visibleArtifactId = artifact.artifactId;
    _visibleRequestId = ack.intentRequestId;
    _peeked.clear();
    return prepared;
  }

  bool _foregroundAckMatches(
    RitoForegroundHandoffAck ack, {
    required RitoArtifact artifact,
    required int? expectedVisibleArtifactId,
  }) {
    return ack.intentRequestId == artifact.requestId &&
        ack.replacedArtifactId == expectedVisibleArtifactId &&
        ack.visibleArtifactId == artifact.artifactId;
  }

  Future<RitoPreparedArtifact> _prepareOwnedArtifact(
    RitoArtifact artifact,
  ) async {
    var prepared = await _fontCache.prepare(
      artifact: artifact,
      readResource: (reference) => _readOwnedResource(artifact, reference),
    );
    RitoArtifactImageLease? imageLease;
    try {
      final imageCache = _imageCache;
      if (imageCache != null) {
        imageLease = await imageCache.prepare(
          artifact: artifact,
          readResource: (reference) => _readImageResource(artifact, reference),
        );
        prepared = RitoPreparedArtifact.withImageLease(
          fontPrepared: prepared,
          imageLease: imageLease,
        );
      }
      final resourcePreparer = _resourcePreparer;
      if (resourcePreparer != null) {
        await resourcePreparer(
          artifact: artifact,
          readResource: (reference) => _readOwnedResource(artifact, reference),
        );
      }
      _requireOpen();
      if (imageLease != null) {
        final previous = _imageLeases[artifact.artifactId];
        if (previous != null) {
          throw StateError('Artifact already owns an image lease.');
        }
        _imageLeases[artifact.artifactId] = imageLease;
      }
      return prepared;
    } on Object {
      imageLease?.release();
      rethrow;
    }
  }

  Future<void> _discardFailedArtifact(RitoArtifact artifact) async {
    if (!_liveArtifacts.remove(artifact.artifactId) || _closing) {
      return;
    }
    try {
      await gateway.releaseArtifact(
        sessionId: sessionId,
        artifactId: artifact.artifactId,
      );
      _releaseImageLease(artifact.artifactId);
    } on Object catch (error, stackTrace) {
      await _failClosedAfterCleanupFailure(
        requestId: artifact.requestId,
        cleanupError: error,
        cleanupStackTrace: stackTrace,
      );
    }
  }

  Future<void> _releaseSupersededArtifact(RitoArtifact artifact) async {
    if (_closing) {
      return;
    }
    try {
      await gateway.releaseArtifact(
        sessionId: sessionId,
        artifactId: artifact.artifactId,
      );
    } on Object catch (error, stackTrace) {
      await _failClosedAfterCleanupFailure(
        requestId: artifact.requestId,
        cleanupError: error,
        cleanupStackTrace: stackTrace,
      );
    }
  }

  Future<void> _discardSupersededArtifact(RitoArtifact artifact) async {
    if (!_liveArtifacts.remove(artifact.artifactId) || _closing) {
      return;
    }
    try {
      await gateway.releaseArtifact(
        sessionId: sessionId,
        artifactId: artifact.artifactId,
      );
      _releaseImageLease(artifact.artifactId);
    } on Object catch (error, stackTrace) {
      await _failClosedAfterCleanupFailure(
        requestId: artifact.requestId,
        cleanupError: error,
        cleanupStackTrace: stackTrace,
      );
    }
  }

  Future<Never> _failClosedAfterCleanupFailure({
    required int requestId,
    required Object cleanupError,
    required StackTrace cleanupStackTrace,
  }) async {
    var invalidation = _invalidation;
    if (invalidation == null) {
      invalidation = cleanupError is RitoNativeSessionInvalidatedException
          ? cleanupError
          : RitoNativeSessionInvalidatedException(
              sessionId: sessionId,
              requestId: requestId,
              cleanupError: cleanupError,
            );
      _invalidation = invalidation;
      _terminalFailure = invalidation;
      _terminalFailureStackTrace = cleanupStackTrace;
    }
    try {
      await dispose();
    } on Object catch (disposeError) {
      final currentCleanupError = invalidation.cleanupError;
      if (currentCleanupError is! _CleanupAndDisposeFailure) {
        invalidation = RitoNativeSessionInvalidatedException(
          sessionId: invalidation.sessionId,
          requestId: invalidation.requestId,
          cleanupError: _CleanupAndDisposeFailure(
            cleanupError: currentCleanupError,
            disposeError: disposeError,
          ),
        );
        _invalidation = invalidation;
        _terminalFailure = invalidation;
        _terminalFailureStackTrace = cleanupStackTrace;
      }
    }
    Error.throwWithStackTrace(invalidation, cleanupStackTrace);
  }

  Future<Never> _failClosedAfterOwnershipFailure({
    required int requestId,
    required Object failure,
    required StackTrace failureStackTrace,
  }) {
    return _failClosedAfterCleanupFailure(
      requestId: requestId,
      cleanupError: failure,
      cleanupStackTrace: failureStackTrace,
    );
  }
}

final class _NativeAndImageDisposeFailure implements Exception {
  const _NativeAndImageDisposeFailure(this.nativeFailure, this.imageFailure);

  final Object nativeFailure;
  final Object imageFailure;

  @override
  String toString() {
    return 'Native session disposal failed ($nativeFailure), and image '
        'cleanup also failed ($imageFailure).';
  }
}

final class _CleanupAndDisposeFailure implements Exception {
  const _CleanupAndDisposeFailure({
    required this.cleanupError,
    required this.disposeError,
  });

  final Object cleanupError;
  final Object disposeError;

  @override
  String toString() {
    return 'Artifact cleanup failed ($cleanupError), then native session '
        'disposal failed ($disposeError).';
  }
}

final class _NavigationTicket {
  _NavigationTicket({
    required this.sessionId,
    required this.requestId,
    required this.priorSettlement,
  }) {
    settlement = priorSettlement.then((_) => _completion.future);
  }

  final int sessionId;
  final int requestId;
  final Future<void> priorSettlement;
  final Completer<void> _completion = Completer<void>();
  late final Future<void> settlement;
  bool isSuperseded = false;
  int? replacementRequestId;

  RitoNavigationSupersededException get exception {
    return RitoNavigationSupersededException(
      sessionId: sessionId,
      requestId: requestId,
      replacementRequestId: replacementRequestId,
    );
  }

  void markSuperseded({int? replacementRequestId}) {
    isSuperseded = true;
    this.replacementRequestId = replacementRequestId;
  }

  void complete() {
    if (!_completion.isCompleted) {
      _completion.complete();
    }
  }
}

/// Raised when an artifact of this session is no longer live.
///
/// This is the retryable half of "cannot serve that artifact": the page
/// it described was superseded, most often by background pagination
/// handing off a whole-book artifact that the host adopted.
///
/// Reissue against the current artifact — but reissue the *work*, not
/// just the argument. The reason an artifact gets superseded is usually
/// that the book was laid out again, so positions taken from the old
/// response do not survive the swap: a [RitoSearchResult]'s `pageIndex`
/// and its [RitoTextPosition]s describe the old artifact's pagination
/// and mean something else (or nothing) on the new one. Run the query
/// again and use the hits it returns. What does carry across is the
/// hit's [RitoLocator], which is anchored to source text rather than to
/// pagination.
///
/// A genuinely wrong artifact — one from another session — raises
/// [ArgumentError] instead, and retrying that would loop forever.
final class RitoArtifactNotLiveException implements Exception {
  const RitoArtifactNotLiveException({
    required this.sessionId,
    required this.artifactId,
  });

  final int sessionId;
  final int artifactId;

  @override
  String toString() =>
      'RitoArtifactNotLiveException: artifact $artifactId is no longer live '
      'in Rito session $sessionId; reissue against the current artifact.';
}

RitoArtifactRequest _withSessionRenderRatio(
  RitoArtifactRequest request,
  double pixelRatio,
) => request.layout.renderRatio == null
    ? request.withLayout(request.layout.withRenderRatio(pixelRatio))
    : request;

import 'dart:async';
import 'dart:collection';
import 'dart:ui' as ui;

import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';

import '../image/artifact_image_cache.dart';
import '../native/pinned_font_policy.dart';
import '../protocol/artifact_models.dart';
import '../protocol/primitive_models.dart' show RitoImageFallbackState;
import '../render/font_envelope.dart';

typedef RitoFontResourceReader =
    Future<RitoResource> Function(RitoResourceRef reference);

const int _fontPrepareConcurrency = 4;

/// Registers an EPUB font with the Flutter engine on the UI isolate.
abstract interface class RitoFontRegistrar {
  Future<void> register(RitoFontRef font, Uint8List bytes);
}

final class RitoFlutterFontRegistrar implements RitoFontRegistrar {
  const RitoFlutterFontRegistrar();

  @override
  Future<void> register(RitoFontRef font, Uint8List bytes) async {
    if (_isWoff(bytes)) {
      throw UnsupportedError(
        'Flutter FontLoader accepts OTF/TTF bytes, but ${font.href} is WOFF. '
        'Provide a transcoding RitoFontRegistrar or native SFNT bytes.',
      );
    }
    final loader = FontLoader(font.family)
      ..addFont(Future<ByteData>.value(ByteData.sublistView(bytes)));
    await loader.load();
  }

  bool _isWoff(Uint8List bytes) {
    if (bytes.length < 4) {
      return false;
    }
    return bytes[0] == 0x77 &&
        bytes[1] == 0x4f &&
        bytes[2] == 0x46 &&
        (bytes[3] == 0x46 || bytes[3] == 0x32);
  }
}

/// An artifact whose declared font faces have completed Flutter registration.
///
/// The private constructor prevents a page surface from being created from a
/// decoded-but-unprepared artifact.
final class RitoPreparedArtifact {
  const RitoPreparedArtifact._(this.artifact, [this._imageLease])
    : _testImages = null;

  const RitoPreparedArtifact._forTest(this.artifact, this._testImages)
    : _imageLease = null;

  /// Builds a prepared artifact without going through font or image
  /// preparation, for host tests that exercise what happens *after* an
  /// artifact arrives (pump-and-adopt, page-number regression, texture
  /// invalidation, link and image flows).
  ///
  /// Pass [images] — hrefs to `ui.Image`s the test made itself — to
  /// paint a page whose display list draws images; the artifact then
  /// resolves them exactly as a session-prepared one would. Omit it and
  /// [hasPreparedImages] stays false and [resolveImage] throws, because
  /// nothing was prepared and a page that painted blanks would be
  /// asserting against a lie.
  ///
  /// The test owns any image it passes: this does not dispose them.
  @visibleForTesting
  factory RitoPreparedArtifact.forTest(
    RitoArtifact artifact, {
    Map<String, ui.Image>? images,
  }) => RitoPreparedArtifact._forTest(
    artifact,
    images == null ? null : Map<String, ui.Image>.unmodifiable(images),
  );

  final RitoArtifact artifact;
  final RitoArtifactImageLease? _imageLease;
  final Map<String, ui.Image>? _testImages;

  int get sessionId => artifact.sessionId;
  int get requestId => artifact.requestId;
  int get artifactId => artifact.artifactId;
  List<RitoResourceRef> get resources => artifact.resources;
  List<RitoFontRef> get fonts => artifact.fonts;

  bool get hasPreparedImages => _imageLease != null || _testImages != null;

  /// Null means the image's preparation failed and was recorded on the
  /// lease: it paints as absence. So does every image of a page the session
  /// let go of: a view can paint once more between its session closing and
  /// its own removal. An href nothing prepared still throws.
  ui.Image? resolveImage(String href) {
    final testImages = _testImages;
    if (testImages != null) {
      final image = testImages[href];
      if (image == null) {
        throw StateError('Test artifact has no image for $href.');
      }
      return image;
    }
    final lease = _imageLease;
    if (lease == null) {
      throw StateError('Artifact images were not prepared by this session.');
    }
    return lease.isReleased ? null : lease.resolveImage(href);
  }

  /// The placeholder that stands in [href]'s place now, if any; images a
  /// test supplied never need one.
  RitoImageFallbackState? imageFallback(String href) =>
      _imageLease?.fallbackState(href);

  /// The opacity [href] paints at: below one while a late image fades in.
  double imageOpacity(String href) => _imageLease?.imageOpacity(href) ?? 1;

  /// Completes once every image this artifact draws has landed or failed;
  /// a page never waits for it, but a host capturing a finished page may.
  Future<void> get imagesSettled =>
      _imageLease?.settled ?? Future<void>.value();

  /// Notifies whenever what this artifact's page paints for its images
  /// changes; null when nothing about them can change.
  Listenable? get imageChanges => _imageLease;

  factory RitoPreparedArtifact.withImageLease({
    required RitoPreparedArtifact fontPrepared,
    required RitoArtifactImageLease imageLease,
  }) {
    if (fontPrepared._imageLease != null) {
      throw StateError('Prepared artifact already owns an image lease.');
    }
    if (fontPrepared.sessionId != imageLease.sessionId ||
        fontPrepared.artifactId != imageLease.artifactId) {
      throw ArgumentError('Image lease identity does not match the artifact.');
    }
    return RitoPreparedArtifact._(fontPrepared.artifact, imageLease);
  }
}

/// Process-wide cache for Flutter font registrations.
///
/// Flutter does not expose an unload operation for dynamically registered
/// fonts. Keeping the successful registration cache process-wide prevents the
/// same immutable face from being registered repeatedly across artifacts and
/// sessions. Failed entries are removed so a later artifact can retry.
final class RitoArtifactFontCache {
  RitoArtifactFontCache({RitoFontRegistrar? registrar})
    : _registrar = registrar ?? const RitoFlutterFontRegistrar();

  static final RitoArtifactFontCache shared = RitoArtifactFontCache();

  final RitoFontRegistrar _registrar;
  final Set<String> _pinnedAliases = <String>{};
  final _AsyncWorkLimiter _prepareLimiter = _AsyncWorkLimiter(
    _fontPrepareConcurrency,
  );
  final Map<({String family, String fingerprint}), _FontLoadEntry> _loads =
      <({String family, String fingerprint}), _FontLoadEntry>{};

  /// Registers the session's pinned faces under their engine aliases
  /// (`__RitoPinned_<sha256>`): the engine paints every run with the alias
  /// of the exact face it shaped with. Deduplicated
  /// process-wide by alias; fonts cannot be unloaded. Uses Flutter's
  /// `FontLoader` directly — pinned faces are app assets, already
  /// TTF/OTF, so the WOFF-transcoding registrar path does not apply.
  Future<void> registerPinnedFaces(RitoPinnedFontPolicy policy) async {
    for (final face in policy.faces) {
      final alias = face.familyAlias;
      if (!_pinnedAliases.add(alias)) {
        continue;
      }
      try {
        // A bold run on a Regular face synthesizes, exactly where the web
        // reader's canvas does.
        RitoFontEnvelopeStore.shared.register(
          alias,
          face.bytes,
          declaredWeight: face.declaredWeight,
        );
        final loader = FontLoader(alias)
          ..addFont(Future<ByteData>.value(ByteData.sublistView(face.bytes)));
        await loader.load();
      } on Object {
        _pinnedAliases.remove(alias);
        rethrow;
      }
    }
  }

  Future<RitoPreparedArtifact> prepare({
    required RitoArtifact artifact,
    required RitoFontResourceReader readResource,
  }) async {
    _validateDeclarations(artifact);
    final resourceReads = <String, Future<RitoResource>>{};
    Future<RitoResource> readFont(RitoFontRef font) {
      return resourceReads.putIfAbsent(
        font.href,
        () => Future<RitoResource>.sync(
          () => readResource(
            RitoResourceRef(kind: RitoResourceKind.font, href: font.href),
          ),
        ),
      );
    }

    // A pinned face is already registered under its alias from the bytes
    // the session opened with; only the publication's faces load here.
    await Future.wait<void>(
      artifact.fonts
          .where((font) => !_pinnedAliases.contains(font.family))
          .map(
            (font) => _prepareLimiter.run<void>(
              () => _ensureRegistered(artifact, font, () => readFont(font)),
            ),
          ),
    );
    return RitoPreparedArtifact._(artifact);
  }

  Future<void> _ensureRegistered(
    RitoArtifact artifact,
    RitoFontRef font,
    Future<RitoResource> Function() readResource,
  ) {
    final key = (family: font.family, fingerprint: font.shapeFingerprint);
    final existing = _loads[key];
    if (existing != null) {
      if (existing.byteLength != font.byteLength) {
        return Future<void>.error(
          FormatException(
            'Conflicting byte lengths for font ${font.family} '
            '(${font.shapeFingerprint}).',
          ),
        );
      }
      if (existing.isLoaded) {
        return Future<void>.value();
      }
      return _waitFor(key, existing, existing.future!);
    }
    final entry = _FontLoadEntry(
      byteLength: font.byteLength,
      future: _register(artifact, font, readResource),
    );
    _loads[key] = entry;
    return _waitFor(key, entry, entry.future!);
  }

  Future<void> _register(
    RitoArtifact artifact,
    RitoFontRef font,
    Future<RitoResource> Function() readResource,
  ) async {
    final resource = await readResource();
    if (resource.artifactId != artifact.artifactId ||
        resource.kind != RitoResourceKind.font ||
        resource.href != font.href) {
      throw StateError('Font resource ownership does not match its artifact.');
    }
    if (resource.bytes.length != font.byteLength) {
      throw FormatException(
        'Font ${font.family} declared ${font.byteLength} bytes but received '
        '${resource.bytes.length}.',
      );
    }
    await _registrar.register(font, resource.bytes);
    // The painter reads the face's declared weight from the store (see
    // RitoFontEnvelopeStore), so a bold run does not embolden a face the
    // book already ships as its bold. Non-sfnt payloads are ignored.
    RitoFontEnvelopeStore.shared.register(
      font.family,
      resource.bytes,
      declaredWeight: font.weight,
    );
    RitoFontEnvelopeStore.shared.registerFeatures(font.family, font.features);
  }

  Future<void> _waitFor(
    ({String family, String fingerprint}) key,
    _FontLoadEntry entry,
    Future<void> future,
  ) async {
    try {
      await future;
      if (identical(_loads[key], entry)) {
        entry.markLoaded();
      }
    } on Object {
      if (identical(_loads[key], entry)) {
        _loads.remove(key);
      }
      rethrow;
    }
  }

  void _validateDeclarations(RitoArtifact artifact) {
    final resourceHrefs = artifact.resources
        .where((resource) => resource.kind == RitoResourceKind.font)
        .map((resource) => resource.href)
        .toSet();
    final declarations = <({String family, String fingerprint}), RitoFontRef>{};
    for (final font in artifact.fonts) {
      if (font.family.isEmpty ||
          font.href.isEmpty ||
          font.shapeFingerprint.isEmpty ||
          font.byteLength <= 0) {
        throw const FormatException('Artifact contains an invalid font face.');
      }
      if (!resourceHrefs.contains(font.href)) {
        throw FormatException(
          'Artifact font ${font.family} does not have a font resource.',
        );
      }
      final key = (family: font.family, fingerprint: font.shapeFingerprint);
      final previous = declarations[key];
      if (previous != null && previous.byteLength != font.byteLength) {
        throw FormatException(
          'Artifact contains conflicting declarations for ${font.family}.',
        );
      }
      declarations[key] = font;
    }
  }
}

final class _FontLoadEntry {
  _FontLoadEntry({required this.byteLength, required this.future});

  final int byteLength;
  Future<void>? future;
  bool isLoaded = false;

  void markLoaded() {
    future = null;
    isLoaded = true;
  }
}

final class _AsyncWorkLimiter {
  _AsyncWorkLimiter(this.limit);

  final int limit;
  final Queue<Future<void> Function()> _queue =
      Queue<Future<void> Function()>();
  int _active = 0;

  Future<T> run<T>(Future<T> Function() task) {
    final completion = Completer<T>();
    _queue.add(() async {
      try {
        completion.complete(await task());
      } on Object catch (error, stackTrace) {
        completion.completeError(error, stackTrace);
      } finally {
        _active -= 1;
        _drain();
      }
    });
    _drain();
    return completion.future;
  }

  void _drain() {
    while (_active < limit && _queue.isNotEmpty) {
      _active += 1;
      unawaited(_queue.removeFirst()());
    }
  }
}

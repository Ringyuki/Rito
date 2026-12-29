import 'artifact_models.dart';

enum RitoSpreadMode {
  single,
  double,

  /// Each chapter one continuous strip read through windows the size of
  /// the viewport, every window its own spread. A book whose pages progress
  /// right to left scrolls leftwards, others down (the revision layout's
  /// scroll axis); a chapter whose blocks run across the book's axis is
  /// paginated instead, each page one window. Window `k` of a strip covers
  /// the chapter's CSS block range `[k·L, (k+1)·L)` from its block start
  /// (`L` the viewport's height, or its width for a leftward strip; the last
  /// window ends at the chapter's extent) and the device pixels
  /// `[D(k), D(k+1))` along the axis, `D(k) = floor(k·L·ratio + 0.5)`, the
  /// last ending at `floor(extent·ratio + 0.5)`: the windows tile the
  /// chapter. A leftward strip starts at the right edge of its first window.
  scrolled,
}

final class RitoLayoutRequest {
  const RitoLayoutRequest({
    required this.viewportWidth,
    required this.viewportHeight,
    required this.marginTop,
    required this.marginRight,
    required this.marginBottom,
    required this.marginLeft,
    required this.spreadMode,
    required this.firstPageAlone,
    required this.spreadGap,
    required this.rootFontSize,
    this.lineHeightOverride,
    this.fontFamilyOverride,
    this.lineHeightForce = true,
    this.fontFamilyForce = true,
    this.userStylesheet,
    this.renderRatio,
  });

  final double viewportWidth;
  final double viewportHeight;
  final double marginTop;
  final double marginRight;
  final double marginBottom;
  final double marginLeft;
  final RitoSpreadMode spreadMode;
  final bool firstPageAlone;
  final double spreadGap;
  final double rootFontSize;

  /// Reader line-height, applied as `line-height: <value>` over the whole
  /// publication. It is a **unitless CSS scale relative to font size** —
  /// 1.5 means 1.5x, not 1.5px — so it is the "line height scale" a
  /// reader setting exposes. Null leaves the book's own line heights
  /// alone. [lineHeightForce] decides how far it reaches.
  final double? lineHeightOverride;

  /// Whether [lineHeightOverride] outranks the publication's own
  /// declarations (`!important`, the default). Unforced, a rule the book
  /// wrote for an element keeps its value and only text that inherits
  /// takes the reader's. Ignored without an override.
  final bool lineHeightForce;

  /// The same choice for [fontFamilyOverride]: forced (the default) it
  /// replaces the book's own families everywhere; unforced, a title or an
  /// icon span the author gave a face keeps it.
  final bool fontFamilyForce;

  /// The application's own CSS, cascaded as a user stylesheet: a
  /// declaration marked `!important` outranks the book's (its `style`
  /// attributes included), any other yields to it. Null for none. It cannot
  /// import sheets or bring fonts.
  final String? userStylesheet;

  /// Device pixels per CSS pixel the artifact is rasterized at. Every
  /// raster snap in the display list lands on that grid; pagination is
  /// identical at every ratio. Null means the session's pixel ratio
  /// (`RitoReaderSession.open`'s `imagePixelRatio`), which is what a
  /// host painting 1:1 on its device wants.
  final double? renderRatio;

  /// This layout at [renderRatio].
  RitoLayoutRequest withRenderRatio(double renderRatio) => RitoLayoutRequest(
    viewportWidth: viewportWidth,
    viewportHeight: viewportHeight,
    marginTop: marginTop,
    marginRight: marginRight,
    marginBottom: marginBottom,
    marginLeft: marginLeft,
    spreadMode: spreadMode,
    firstPageAlone: firstPageAlone,
    spreadGap: spreadGap,
    rootFontSize: rootFontSize,
    lineHeightOverride: lineHeightOverride,
    fontFamilyOverride: fontFamilyOverride,
    lineHeightForce: lineHeightForce,
    fontFamilyForce: fontFamilyForce,
    userStylesheet: userStylesheet,
    renderRatio: renderRatio,
  );

  /// Reader font family, applied as `font-family: <list>` over the whole
  /// publication; forced (see [fontFamilyForce], the default) it replaces
  /// the book's own families rather than sitting behind them. The value
  /// is a **CSS font-family list**:
  /// `'Noto Serif JP, serif'` is valid and preferred.
  ///
  /// Each name resolves like a browser resolves it against installed
  /// fonts: to the publication's `@font-face` family of that name, else to
  /// the host face of that name (the session's pinned faces and those
  /// added with [RitoReaderSession.addFontFaces]). A generic resolves to
  /// the host faces of its role. A name nothing answers to is skipped —
  /// check a reader's choice with [RitoReaderSession.unresolvedFontFamilies]
  /// and build choices from [RitoReaderSession.fontCatalog].
  final String? fontFamilyOverride;
}

final class RitoAdjacentDirection {
  const RitoAdjacentDirection._(this.name);

  final String name;

  static const RitoAdjacentDirection previous = RitoAdjacentDirection._(
    'previous',
  );
  static const RitoAdjacentDirection next = RitoAdjacentDirection._('next');
}

final class RitoAdjacentRequest {
  const RitoAdjacentRequest({
    required this.sessionId,
    required this.requestId,
    required this.fromArtifactId,
    required this.direction,
  });

  final int sessionId;
  final int requestId;
  final int fromArtifactId;
  final RitoAdjacentDirection direction;
}

/// One spread of the revision behind an artifact, addressed by its
/// position in that revision's layout.
final class RitoSpreadRequest {
  const RitoSpreadRequest({
    required this.sessionId,
    required this.requestId,
    required this.fromArtifactId,
    required this.spreadIndex,
  });

  final int sessionId;
  final int requestId;
  final int fromArtifactId;
  final int spreadIndex;
}

final class RitoArtifactRequest {
  const RitoArtifactRequest({
    required this.sessionId,
    required this.requestId,
    required this.layout,
    required this.locator,
    this.textProfile = RitoTextProfile.platformStringRuns,
  });

  final int sessionId;
  final int requestId;
  final RitoLayoutRequest layout;
  final RitoLocator locator;
  final RitoTextProfile textProfile;

  /// This request with [layout] in place of its own.
  RitoArtifactRequest withLayout(RitoLayoutRequest layout) =>
      RitoArtifactRequest(
        sessionId: sessionId,
        requestId: requestId,
        layout: layout,
        locator: locator,
        textProfile: textProfile,
      );

  /// This request under [requestId] in place of its own.
  RitoArtifactRequest withRequestId(int requestId) => RitoArtifactRequest(
    sessionId: sessionId,
    requestId: requestId,
    layout: layout,
    locator: locator,
    textProfile: textProfile,
  );
}

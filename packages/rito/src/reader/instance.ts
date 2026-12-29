import type {
  ChapterRange,
  FootnoteEntry,
  LayoutConfig,
  LogLevel,
  PackageMetadata,
  ReaderAnnotationTarget,
  ReaderAnnotationTargetResolution,
  ReaderDocumentSourceSpan,
  ReaderSourcePosition,
  ReaderLocator,
  ReaderLocatorMatchedBy,
  ReaderLocatorResolution,
  ReaderMargin,
  ReaderPageReadingAnchor,
  ReaderPageSemantics,
  ReaderScrollLayout,
  ReaderSpreadMode,
  ReaderGlTarget,
  ReaderPageTargets,
  ReaderTextSelectionMovement,
  Rect,
  SearchOptions,
  SearchResult,
  Spread,
  TocEntry,
} from './model';

export interface ReaderTextPoint {
  readonly pageIndex: number;
  readonly x: number;
  readonly y: number;
}
/**
 * A caret in page-content space: the segment across its line, as a rect with
 * no extent along the line — `width` 0 on a horizontal line, `height` 0 down a
 * vertical one.
 */
export interface ReaderTextCaretGeometry {
  readonly x: number;
  readonly y: number;
  readonly width: number;
  readonly height: number;
}
/**
 * The writing mode of the line a caret is on. An arrow key moves a caret on a
 * `vertical-rl` line the way the key a quarter turn from it moves one on a
 * horizontal line (down is forward along the line, left is the next line).
 */
export type ReaderWritingMode = 'horizontal-tb' | 'vertical-rl';
export type ReaderTextInteractionUnavailableReason =
  | 'shapeUnavailable'
  | 'sourceUnavailable'
  | 'unsupportedTransform'
  | 'visualGeometryUnavailable'
  | 'invalidCaret'
  | 'differentChapter';
declare const readerTextCaretBrand: unique symbol;
/** Exact caret for one Reader revision; pass this branded object itself to range resolution. */
export interface ReaderTextCaret {
  readonly [readerTextCaretBrand]: true;
  /** Page owning this caret's page-local geometry. */
  readonly pageIndex: number;
  readonly geometry: ReaderTextCaretGeometry;
  readonly writingMode: ReaderWritingMode;
  readonly sourceLocator: ReaderLocator;
}
export type ReaderTextCaretResolution =
  | {
      readonly status: 'resolved';
      readonly pageIndex: number;
      readonly spreadIndex: number;
      readonly caret: ReaderTextCaret;
    }
  | {
      readonly status: 'unavailable';
      readonly pageIndex: number;
      readonly spreadIndex: number;
      readonly reason: ReaderTextInteractionUnavailableReason;
    }
  | {
      readonly status: 'miss';
      readonly pageIndex: number;
      readonly spreadIndex: number;
    };
export interface ReaderExactTextRangeRect extends Rect {
  readonly pageIndex: number;
  readonly spreadIndex: number;
}
export type ReaderExactSourceRangeRequest = Required<Pick<ReaderLocator, 'href' | 'sourceRange'>>;
export interface ReaderExactSourceRange {
  readonly selectedText: string;
  readonly sourceLocator: ReaderLocator;
  readonly rects: readonly ReaderExactTextRangeRect[];
}
export type ReaderExactSourceRangeResolution =
  | { readonly status: 'resolved'; readonly range: ReaderExactSourceRange }
  | {
      readonly status: 'pending';
      readonly reason: 'notPaginated' | 'noPageProjection';
    }
  | {
      readonly status: 'unavailable';
      readonly reason: ReaderTextInteractionUnavailableReason;
    };
export interface ReaderTextRange {
  readonly anchor: ReaderTextCaret;
  readonly focus: ReaderTextCaret;
  readonly start: ReaderTextCaret;
  readonly end: ReaderTextCaret;
  readonly selectedText: string;
  readonly sourceSpan: ReaderDocumentSourceSpan;
  /** Backward-compatible exact locator for a range contained in one source resource. */
  readonly sourceLocator?: ReaderLocator | undefined;
  readonly rects: readonly ReaderExactTextRangeRect[];
}

export type ReaderTextRangeResolution =
  | { readonly status: 'resolved'; readonly range: ReaderTextRange }
  | {
      readonly status: 'unavailable';
      readonly reason: ReaderTextInteractionUnavailableReason;
    };

export type ReaderTextSelectionGranularity = 'word' | 'paragraph';

export interface ReaderTextSelectionMovementRequest {
  readonly anchor: ReaderTextCaret;
  readonly focus: ReaderTextCaret;
  readonly movement: ReaderTextSelectionMovement;
  readonly preferredInlinePosition?: number | undefined;
  readonly preferredBlockPosition?: number | undefined;
}

export type ReaderTextSelectionMovementResolution =
  | {
      readonly status: 'resolved';
      readonly range: ReaderTextRange;
      readonly preferredInlinePosition?: number | undefined;
      readonly preferredBlockPosition?: number | undefined;
    }
  | { readonly status: 'boundary'; readonly boundary: 'start' | 'end' }
  | { readonly status: 'pending'; readonly boundary: 'start' | 'end' }
  | {
      readonly status: 'unavailable';
      readonly reason: ReaderTextInteractionUnavailableReason;
    };

export interface ReaderTextRangeFromPointsRequest {
  readonly anchor: ReaderTextPoint;
  readonly focus: ReaderTextPoint;
  readonly granularity: ReaderTextSelectionGranularity;
}

export type ReaderTextRangeFromPointsResolution =
  | { readonly status: 'resolved'; readonly range: ReaderTextRange }
  | {
      readonly status: 'unavailable';
      readonly reason: ReaderTextInteractionUnavailableReason;
    }
  | { readonly status: 'miss' };

export interface ReaderTextSelectionInteractions {
  resolveCaret(point: ReaderTextPoint): Promise<ReaderTextCaretResolution | undefined>;
  resolveTextRange(
    anchor: ReaderTextCaret,
    focus: ReaderTextCaret,
  ): Promise<ReaderTextRangeResolution | undefined>;
  /** Atomically rebind a stable-prefix caret and resolve a point in the current revision. */
  resolveTextRangeToPoint(
    anchor: ReaderTextCaret,
    focus: ReaderTextPoint,
  ): Promise<ReaderTextRangeFromPointsResolution | undefined>;
  resolveTextRangeFromPoints(
    request: ReaderTextRangeFromPointsRequest,
  ): Promise<ReaderTextRangeFromPointsResolution | undefined>;
  /** Atomically advances the focus caret and resolves the exact range in one revision. */
  resolveTextSelectionMovement?(
    request: ReaderTextSelectionMovementRequest,
  ): Promise<ReaderTextSelectionMovementResolution | undefined>;
  /**
   * The range a durable source range spans in the committed layout, with
   * both its carets: how a selection made in one layout is found in the
   * next. Undefined when a newer layout replaced the one it was asked of.
   */
  resolveTextRangeFromSource?(
    request: ReaderExactSourceRangeRequest,
  ): Promise<ReaderTextRangeResolution | undefined>;
}

/** Optional atomic capability for revision-safe semantic interaction reads. */
export interface ReaderInteractions {
  /** Gates visual/geometry reads; durable source reads may continue on the canonical revision. */
  readonly enabled: boolean;
  /** Exact native text selection, when supported by the backing reader. */
  readonly textSelection?: ReaderTextSelectionInteractions;
  /** Projects a durable source range through the active committed native revision. */
  resolveExactSourceRange?(
    request: ReaderExactSourceRangeRequest,
  ): Promise<ReaderExactSourceRangeResolution | undefined>;
  /** Builds the persisted annotation target for a source range, normally a selection's. */
  createAnnotationTarget?(
    request: ReaderExactSourceRangeRequest,
  ): Promise<ReaderAnnotationTarget | undefined>;
  /** Finds a stored annotation target in the chapter as it is now. */
  resolveAnnotationTarget?(
    target: ReaderAnnotationTarget,
  ): Promise<ReaderAnnotationTargetResolution | undefined>;
  /** The TOC entry a source position reads under, decided on the source alone. */
  tocEntryAtPosition?(position: ReaderSourcePosition): Promise<TocEntry | null | undefined>;
  /** -1, 0 or 1 as the first source position reads before, at or after the second. */
  compareSourcePositions?(
    first: ReaderSourcePosition,
    second: ReaderSourcePosition,
  ): Promise<-1 | 0 | 1 | undefined>;
  /** Native document-order accessibility content for one committed page. */
  getPageSemantics?(pageIndex: number): Promise<ReaderPageSemantics | undefined>;
  /** Durable source identity for the first readable content on one committed page. */
  getPageReadingAnchor?(pageIndex: number): Promise<ReaderPageReadingAnchor | undefined>;
  getPageTargets(pageIndex: number): Promise<ReaderPageTargets | undefined>;
  getFootnote(key: string): Promise<FootnoteEntry | undefined>;
  resolveLocator(locator: ReaderLocator): Promise<ReaderLocatorResolution | undefined>;
}

export interface ReaderPinnedFontPolicy {
  readonly schemaVersion: 1;
  readonly faces: readonly {
    /** Copied on open; the caller's buffer remains owned and attached. */
    readonly bytes: ArrayBuffer;
    readonly expectedSha256: string;
    readonly genericRole: 'serif' | 'sansSerif' | 'monospace';
    readonly language?: string | undefined;
  }[];
}

/** A host face added to an open reader; its bytes are copied. */
export type ReaderHostFontFace = ReaderPinnedFontPolicy['faces'][number];

/** One face of a nameable family. */
export interface ReaderFontFamilyFace {
  readonly weight: number;
  readonly style: string;
  /** A host face's SHA-256, the handle it is removed by; null for a publication face. */
  readonly sha256: string | null;
}

/** A family a `font-family` choice can name. */
export interface ReaderFontFamily {
  /** The name to write in a `font-family` list. */
  readonly name: string;
  /** A host face (the pinned policy and later additions) or the book's own `@font-face`. */
  readonly source: 'host' | 'publication';
  /** The generic family a host family serves; null for a publication's. */
  readonly genericRole: 'serif' | 'sansSerif' | 'monospace' | null;
  /** A host family's language (`und` serves every language); null for a publication's. */
  readonly language: string | null;
  readonly faces: readonly ReaderFontFamilyFace[];
}

/**
 * Every family a `font-family` choice can name in the open book: the host's
 * faces by the family their name tables declare, then the book's own
 * `@font-face` families. A generic (`serif`, `sans-serif`, `monospace`)
 * resolves to the host families of its role.
 */
export interface ReaderFontCatalog {
  readonly families: readonly ReaderFontFamily[];
}

/**
 * A publication split by `@ritojs/pack` and delivered a shard at a time. The
 * skeleton carries every chapter, stylesheet and font, so the reader opens
 * and lays the whole book out from it; `loadShards` is called the first
 * time a page reads an image, and for images ahead of need while the reader
 * is idle. A rejected load fails only the read that needed it.
 */
export interface ReaderShardedPublication {
  readonly skeleton: ArrayBuffer;
  /** The skeleton's 32-byte key when the shards are encrypted. */
  readonly key?: Uint8Array | undefined;
  loadShards(shardIds: readonly number[]): Promise<readonly ReaderPublicationShard[]>;
}

export interface ReaderPublicationShard {
  readonly id: number;
  readonly bytes: ArrayBuffer | Uint8Array;
  /** The shard's own 32-byte key when the shards are encrypted. */
  readonly key?: Uint8Array | undefined;
}

/** A whole EPUB archive, or a publication delivered as shards. */
export type ReaderPublication = ArrayBuffer | ReaderShardedPublication;

export interface ReaderOptions {
  readonly width: number;
  readonly height: number;
  /**
   * Where the book opens, for bindings that support locator-first
   * initialization. A selector that no longer resolves falls back to the
   * locator's coarser ones, and an href that names no chapter of the book
   * opens it at its start: the book always opens, and
   * `Reader.initialLocatorMatch` says how far the locator was followed.
   */
  readonly initialLocator?: ReaderLocator | undefined;
  readonly margin?: ReaderMargin;
  readonly spread?: ReaderSpreadMode;
  readonly spreadGap?: number;
  readonly backgroundColor?: string | null;
  readonly foregroundColor?: string | null;
  readonly devicePixelRatio?: number;
  readonly logLevel?: LogLevel;
  readonly fontSize?: number;
  readonly lineHeight?: number;
  readonly lineHeightForce?: boolean;
  readonly fontFamily?: string;
  readonly fontFamilyForce?: boolean;
  /**
   * The application's own CSS, cascaded as a user stylesheet: a declaration
   * marked `!important` outranks the book's, any other yields to it.
   */
  readonly userStylesheet?: string;
  /** Required, immutable fallback faces shared by native shaping and Canvas paint. */
  readonly pinnedFontPolicy?: ReaderPinnedFontPolicy;
}
export interface ReaderThemeOptions {
  readonly backgroundColor?: string | null;
  readonly foregroundColor?: string | null;
}
export interface Reader {
  readonly metadata: PackageMetadata;
  /**
   * What the committed layout covers. A book that has just opened, or whose
   * layout has just changed, commits the chapter being read first
   * (`'chapter'`): pages count from that chapter's first, and `pageCount`,
   * `spreads`, `chapterMap` and every page index describe that chapter
   * alone. The whole book follows and commits again (`'book'`), showing the
   * same page under its book-wide number. Absent means `'book'`.
   */
  readonly layoutScope?: 'chapter' | 'book';
  /** Counts of the committed layout, within its {@link layoutScope}. */
  readonly totalSpreads: number;
  readonly pageCount: number;
  /** Spread selected by the latest committed layout/navigation transaction. */
  readonly activeSpreadIndex: number;
  readonly toc: readonly TocEntry[];
  readonly chapterMap: ReadonlyMap<string, ChapterRange>;
  readonly manifestHrefMap: ReadonlyMap<string, string>;
  /** Navigation records of the committed layout, indexed by spread. */
  readonly spreads: readonly Spread[];
  readonly dpr: number;
  /**
   * How the book opened against `ReaderOptions.initialLocator`: the most
   * precise of its selectors that resolved, or `'bookStart'` when its href
   * named no chapter of this book (a position saved against another
   * edition, or written in a form the book does not use) and the book
   * opened at its start instead. `'href'` when no locator was given.
   */
  readonly initialLocatorMatch?: ReaderLocatorMatchedBy;
  readonly interactions?: ReaderInteractions;
  /** Atomically project a durable locator; cancellation or supersession resolves `undefined`. */
  navigateToLocator?(
    locator: ReaderLocator,
    signal?: AbortSignal,
  ): Promise<ReaderLocatorResolution | undefined>;
  renderSpread(index: number, scale?: number): void;
  /** Paints a loaded spread into a 2D context or a WebGL2 framebuffer, the same pixels either way. */
  renderSpreadTo(
    index: number,
    target: CanvasRenderingContext2D | OffscreenCanvasRenderingContext2D | ReaderGlTarget,
  ): boolean;
  notifyActiveSpread(index: number): void;
  resize(width: number, height: number): void;
  /**
   * Lays the book out again at `ratio` device pixels per CSS pixel (the
   * page zoomed, or the window went to another screen), as `resize` does;
   * `dpr` takes the new ratio when that layout commits.
   */
  setDevicePixelRatio(ratio: number): void;
  setSpreadMode(mode: ReaderSpreadMode): boolean;
  updateLayout(
    width: number,
    height: number,
    spreadMode?: ReaderSpreadMode,
    margin?: ReaderMargin,
  ): boolean;
  /**
   * Holds the whole-book layout back until the returned function is
   * called; holds nest. A step of it occupies the session for as long as
   * the book takes, so a host about to ask for layouts in quick succession
   * (the sizes of a window being resized) holds it and has each one laid
   * out at once. The spreads beside the one shown load once it is released.
   */
  holdBookLayout?(): () => void;
  setTheme(options: ReaderThemeOptions): void;
  findPage(entry: TocEntry): number | undefined;
  findSpread(pageIndex: number): number | undefined;
  resolveTocEntry(entry: TocEntry): { pageIndex: number; spreadIndex: number } | undefined;
  search?(
    query: string,
    options?: SearchOptions,
  ): readonly SearchResult[] | Promise<readonly SearchResult[]>;
  findActiveTocEntry(pageIndex: number): TocEntry | undefined;
  getCanvasSize(scale?: number): { width: number; height: number };
  getLayoutGeometry(): Readonly<LayoutConfig>;
  /** The committed layout's windows, when the reader is scrolled. */
  getScrollLayout(): ReaderScrollLayout | undefined;
  getImageBlobUrl(src: string): string | undefined | Promise<string | undefined>;
  setTypography(opts: {
    fontSize?: number | null;
    lineHeight?: number | null;
    lineHeightForce?: boolean;
    fontFamily?: string | null;
    fontFamilyForce?: boolean;
    userStylesheet?: string | null;
  }): boolean;
  /** Every family a `font-family` choice can name in the open book. */
  fonts?(): Promise<ReaderFontCatalog>;
  /**
   * The names in a CSS `font-family` list no family in {@link fonts}
   * answers to. Layout skips such a name the way a browser skips an
   * uninstalled font; check a reader's choice with this before applying it.
   */
  unresolvedFontFamilies?(familyList: string): Promise<readonly string[]>;
  /**
   * Adds host faces (a system font, one the reader imported) after the
   * pinned policy's and lays the book out again. A face is named by its
   * family in a `font-family` list, and joins the faces of its generic role
   * behind those already there, so a generic reaches it for text the earlier
   * faces do not cover. A face may share its role and language with another.
   */
  addFontFaces?(faces: readonly ReaderHostFontFace[]): Promise<void>;
  /** Removes host faces by SHA-256 and lays the book out again; one face must remain. */
  removeFontFaces?(sha256s: readonly string[]): Promise<void>;
  onSpreadRendered(cb: (spreadIndex: number, spread: Spread) => void): () => void;
  onSpreadContentInvalidated(cb: (spreadIndex: number) => void): () => void;
  onLayoutCommitted(cb: (activeSpreadIndex: number) => void): () => void;
  dispose(): void | Promise<void>;
}

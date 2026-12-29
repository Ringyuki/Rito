# @ritojs/kit

## 4.4.0

### Minor Changes

- b37ecbf: `userStylesheet`, in the reader's options and in `setTypography()`, is CSS of the application's own, cascaded as a browser cascades a user stylesheet: a declaration marked `!important` outranks the book's, `style` attributes included, and any other yields to it. A book is laid out as its CSS asks, so this is where an application changes that: `p, p * { text-wrap-mode: wrap !important }` wraps the paragraphs of a book that asked for `white-space: nowrap`, which otherwise run off the page as they do in a browser.

### Patch Changes

- 064733c: Books with faults a browser forgives open and show what they have. A linked stylesheet the book does not have is left out, only a document's preferred stylesheet set applies (an alternate one failed the book), `media` binds a sheet to its medium, CSS escapes are read, a spine item the manifest does not list is passed over, and an archive footer that miscounts its entries no longer reads as a split archive. A chapter that is not well-formed XML is read the way an HTML parser reads it: one attribute without a value used to leave the whole chapter blank. A table of contents entry or link whose anchor the chapter does not have goes to the chapter's start. `checkPublication()` finds such books readable, and lists the stylesheets and spine items left out in `problems`.
- 5ffdba7: Pages show at their size in Firefox on a screen whose pixel ratio is not 1 (a scaled or high-density display, or a zoomed page). They came out magnified by the ratio and cut off at the canvas's edges: Firefox does not apply a canvas's `zoom` to what it holds.
- Updated dependencies [064733c]
- Updated dependencies [85f4331]
- Updated dependencies [e62ac82]
- Updated dependencies [b37ecbf]
  - @ritojs/core@4.4.0

## 4.3.0

### Minor Changes

- 8184de4: A page turn's motion is the engine's, one implementation for every host: `loadTurnMotion()` (and `loadedTurnMotion()` once a reader has opened) makes a `TurnMotion` — the finger while it holds the turn, the release that decides it, the spring that carries it to rest, a pull against the end of the book, and a turn cut into by another — whose built-in rules take the numbers a host sets, and where physics of the host's own may answer any decision instead. The kit's turns move by it, its `TransitionPhysics` hooks answering where they are given; the turns' paths are the ones they were to within a millionth of a pixel. The paper turn moves by numbers it is given: `PaperTurnModel.motion` and `configure`, and `createPaperTurn({ motion })` (`PaperTurnMotion`), the engine's defaults in their absence.
- bc65321: When a page turn begins, lands and ends, and what a finger, a key or a jump does to a turn on screen, is decided by the engine, one model for every host: `loadedTurnController()` makes a `TurnController` that a host tells what happens and whose actions it carries out. The kit's turns are carried out this way. A turn now lands the reader on its spread when it is decided — a key's as it begins, a finger's when it is let go to turn — and `spreadChange` and `currentSpread` follow then: a drag the finger still holds, or one that goes back, no longer moves the reader and puts it back. Each key pressed during a turn turns a page, a key the way a turn is going back sends it on, a finger holding the page keeps keys from it, and a turn waiting for its page gives way to whatever the reader is asked next, a finger included.

### Patch Changes

- 9acccfc: A finger's speed is measured as touch toolkits measure it: from when it came down, over its last 100 ms, and none once it has held still 40 ms. A short drag held still before it lifts goes back instead of turning the page as if flicked, and so does a nudge after the finger has rested on the page; a flick lifted while moving still turns it.
- Updated dependencies [9acccfc]
- Updated dependencies [3f36c1c]
- Updated dependencies [8184de4]
- Updated dependencies [bc65321]
  - @ritojs/core@4.3.0

## 4.2.0

### Minor Changes

- 36c5e01: A book read in pages and scrolled is one reader: switching between them lays the open book out again instead of opening it a second time. The page controller's `suspend()` hands its reader to another view (its canvas off the page, its page buffers let go, no painting, turns, keys or layouts answered, while its annotations, search and stored position stay and its layout calls still lay the reader out), `resume()` takes it back as laid out then, and `suspended` says which. `useRitoScrollView(controller, { active, paged, scroll })` in `@ritojs/react` runs the switch: the reader laid out scrolled and shown from where the pages were, then paged again from where the view was read. A scroll view has its windows as soon as it is made, so it can be moved before it is mounted, and through every new layout it stays on the window the reader reads, which a chapter laid out alone and the whole book number differently (switching to scrolled used to land at the book's start once the whole book was laid out).
- 10dc4d5: A scroll view says which of the app's highlights the pointer is on, the one drawn on top: its `tap` event carries `highlight` (the highlight's `id` and its `bounds` in screen coordinates), and the new `highlightHover` event tells the one under a resting mouse each time it changes or the strip moves it, null once the mouse leaves or presses, so an app opens an annotation's editor on a tap and shows its tooltip on hover in a scrolled view as a page view's `annotationClick` and `annotationHover` let it.
- 80617e5: A scroll view's `pageLength` says how far a page moves its strip, as PageDown and PageUp move it (the view's length along the axis less two lines), so an app's own page commands — a menu's Previous and Next Page — move it as the keys do.
- 0d1d36d: Scrolled reading: a reader created with `spread: 'scrolled'` lays each chapter out as one continuous strip read through windows the size of the viewport, one window a spread, down the screen, or leftwards for a book whose spine's `page-progression-direction` is `rtl` (its vertical-rl chapters run leftwards as strips; a chapter whose text runs across the book's axis is paginated, each page one window). `getScrollLayout()` gives the windows end to end (axis, window length, each chapter's first spread, window count and extent), a located page's `blockOffset` says where the locator's line starts in its window, and a target the size of a window paints that window alone. The kit's `createScrollController(reader, canvas, { physics, input })` shows the windows end to end on one canvas at whole device pixels, keeps each window's picture while it is near, tells the reader which window is under the reading line, reports where the reader reads at rest and what a tap is on, and moves by `defaultScrollPhysics` or any `ScrollPhysics` an app gives; an app drives it itself with `grab`, `follow`, `release`, `scrollTo`, `scrollBy`, `scrollToSpread` and `scrollToLocator`. The view selects text with a mouse drag or a touch held still across windows (word and paragraph presses, scrolling on near the ends) and moves the selection's focus with Shift chords, following it off screen, draws the selection over each window and finds it again in a new layout (`selection` event, `selectionRects`, `clearSelection`), and `setHighlights` draws an app's search matches or annotations as page rects over the same windows (`viewRects` maps page rects onto the view, `canvas` is what it draws on); with `a11y` it mirrors the text on screen for screen readers once the strip rests. Its `scroll` event says how far through the book the strip is (`progress`, with the view's own length as `viewport`). `useRitoScrollReader` in `@ritojs/react` owns a scrolled reader and its view for a component (`containerRef`, `load`, `unload`, and `progress`, `position` and `selection` as state), and `ScrollSelectionHandles` draws its selection handles for touch input; the kit view gives the handles (`selectionHandles`, `beginSelectionHandleDrag`) in the page controller's shapes.
- a60a757: A vertical-rl page's targets, outline, range rectangles and carets are where its columns are drawn, in the same page-content space as a horizontal page's, paged or scrolled; a scrolled window's records move with its pixels by the device rows it is drawn from. A caret's `geometry` gains `width`: it is the segment across its line, `width` 0 on a horizontal line and `height` 0 down a vertical one, and the kit projects it with that shape. `ReaderTextCaret.writingMode` (`ReaderWritingMode`) is the mode of the caret's line, and the kit's keyboard selection reads an arrow key on a `vertical-rl` focus as the key a quarter turn from it, as the browser does (down moves along the line, left to the next line). The React selection handles hang their knobs off the right and left ends of a caret across a vertical line, as they hang them over and under one across a horizontal line.

### Patch Changes

- 2af0cce: Text selection works in a scroll view a React host mounts through a ref: mounting the view again where it already is no longer lays the strip out again, which ended every drag and double press and, with each rest re-rendering the host, laid the strip out on every frame. While a selection is being made the whole-book layout waits, as it does for the page controller, so a layout landing mid-drag does not end the gesture.
- Updated dependencies [5c5c2f8]
- Updated dependencies [d476ddc]
- Updated dependencies [4c0ba13]
- Updated dependencies [0178e0f]
- Updated dependencies [8bf96f0]
- Updated dependencies [cc9afc4]
- Updated dependencies [6791cfe]
- Updated dependencies [b86054d]
- Updated dependencies [0d03c57]
- Updated dependencies [3ad0c07]
- Updated dependencies [944c668]
- Updated dependencies [0178e0f]
- Updated dependencies [99c9512]
- Updated dependencies [03b361e]
- Updated dependencies [3e89ecb]
- Updated dependencies [83bd58a]
- Updated dependencies [bdb5a60]
- Updated dependencies [74d925f]
- Updated dependencies [07e7378]
- Updated dependencies [3b326b5]
- Updated dependencies [80aecb3]
- Updated dependencies [34957de]
- Updated dependencies [09046bd]
- Updated dependencies [5862528]
- Updated dependencies [8be821b]
- Updated dependencies [a08aef9]
- Updated dependencies [db2b589]
- Updated dependencies [634afd5]
- Updated dependencies [fabed14]
- Updated dependencies [0d1d36d]
- Updated dependencies [9702822]
- Updated dependencies [b8ba189]
- Updated dependencies [635b1af]
- Updated dependencies [a60a757]
- Updated dependencies [ce66af7]
- Updated dependencies [5f36140]
- Updated dependencies [d2f5cb5]
- Updated dependencies [d41c35c]
  - @ritojs/core@4.2.0

## 4.1.0

### Minor Changes

- e58af5e: The paper turn's motion and geometry are the engine's: `loadPaperTurnModel()` in `@ritojs/core` resolves to the engine's model of the turn, and `createPaperTurn()` draws what it lays out, frame for frame what it drew before. Until the engine has loaded, a paper turn is drawn as the built-in `cover` and moved by the built-in physics; `PaintedTransitionEffect.physics` may be `undefined` for that while.

### Patch Changes

- 7188939: In the paper turn with two pages a spread, a leaf left to come down by itself moves at the same pace at any device pixel ratio, as a curled page already did: its motion is told in CSS px, not in the canvas's pixels.
- c17d64e: A finger sliding up or down the page no longer turns it; it turns the page from where it goes across.
- Updated dependencies [3beb603]
- Updated dependencies [e58af5e]
  - @ritojs/core@4.1.0

## 4.0.0

### Major Changes

- 4482738: The controller draws with WebGL2 on its canvas: the pages it keeps are textures painted by `reader.renderSpreadTo`, every frame and the paper turn are drawn on the GPU, and a painted effect's scene is the display's WebGL2 context (`scene.gl`, `scene.page(slot).texture`, `prepare(gl)`) instead of a 2D context; `createController` throws `WebGlUnavailableError` where there is no WebGL2. See docs/migration/v4.md.

### Minor Changes

- 24c2c44: A painted page-turn effect may have `warm(scene)`, called once the pages beside the one shown are painted and no turn is under way; the paper turn copies those pages into its textures then instead of in a turn's first frame.
- f884325: An `'underline'` annotation is painted as a line under its text instead of a fill, and the colours of the selection, search results and annotations without a colour of their own are `HighlightColors`, set by `ControllerOptions.highlightColors` and changed with `controller.setHighlightColors(colors)`.
- 923a497: A page's margins can be set side by side: `ReaderMargin` is one number, `{ x, y }` or `{ top, right, bottom, left }`, and `createReader`'s `margin`, `reader.updateLayout`, `controller.resize` and `useReaderAutoResize`'s `margin` take it. `useReaderAutoResize` now lays the book out again when only one side changes.
- 4482738: The pages are laid out again at the screen's pixel ratio when the page zooms or the window goes to another screen, instead of stretched: `reader.setDevicePixelRatio(ratio)` lays the book out at a new ratio and the controller calls it, and the display canvas is shown pixel for pixel unless a pinch magnifies it.
- 79b9dac: `controller.rangeRects({ href, sourceRange })` resolves to where a source range is on the pages shown, in the screen coordinates of `annotationClick.screenBounds`.
- 0fbab4b: `controller.selectRange({ href, sourceRange })` makes a source range the selection as a reader's drag would, raising `selectionChange`, and resolves whether it did.
- 73165dd: `canDrawWithWebGl2()` tells a host ahead of time whether the controller can draw in this browser, and `useRitoReader` reports `WebGlUnavailableError` before it opens the book instead of after laying it out.
- fb39b32: `controller.search(query, options)` and `useSearch().setQuery(query, options)` take the engine's search options, `caseSensitive` and `wholeWord`, and the book is searched again with them after a relayout.

### Patch Changes

- a5fa80d: The display canvas's drawing buffer is as large as the screen and only grows: a window dragged through a new size every frame reallocated it, and made the page wait for the GPU, on every frame. The canvas shows the buffer's bottom-left corner, as large as its box at the screen's ratio, one buffer pixel per device pixel; `canvas.width` and `canvas.height` are the buffer's size, and a host that reads the display back draws that corner.
- 18323eb: The reader's engine runs on the page's own thread instead of in a Worker, and a layout commit paints at once: the frame in which a window is resized draws the layout for its new size, where the Worker's answer reached the page a frame or more later and most sizes of a drag were never drawn. The whole book behind the page shown lays out a few pages per step, each after the page has had a turn. Opening a book, and the first search or text interaction that lays the rest of a chapter out, hold the page while they run. The package no longer ships a worker entry.
- 668e6e2: A finger held down to select no longer loses its long press when the whole book's layout commits while it waits: the press holds that layout back until it starts a selection or ends as a tap.
- ee5c484: While a window is being resized, the spreads beside the one shown are no longer painted ahead: each was painted for a size the next one replaced, and the reader asked for that next size only once the paint was done. They are painted once no size has come for 300 ms, when the whole-book layout is let go.
- dfc9b1c: A selection survives a relayout: when the book's layout follows the chapter's, or the reader is resized, retypeset or rescaled, the selection is found again by its source range and shown in the new layout, as a browser keeps a selection through a resize. While a selection is being made, the book's layout waits. The reader's text selection gains `resolveTextRangeFromSource()`, which resolves a source range as a range with both its carets, and a range resolved between two carets now comes back with them.
- 1ca0c87: While a window is being resized the controller reads the interaction targets of the spread shown once the size has stood still, instead of on every frame; until then a click on the spread finds none.
- Updated dependencies [a151d3d]
- Updated dependencies [72edd3a]
- Updated dependencies [5bc67f6]
- Updated dependencies [e163e31]
- Updated dependencies [3aef3d1]
- Updated dependencies [c31a349]
- Updated dependencies [18323eb]
- Updated dependencies [7c12275]
- Updated dependencies [567ae7a]
- Updated dependencies [e410c99]
- Updated dependencies [32e2302]
- Updated dependencies [923a497]
- Updated dependencies [9afbb66]
- Updated dependencies [4482738]
- Updated dependencies [f8240fe]
- Updated dependencies [7d67977]
- Updated dependencies [ea14ef6]
- Updated dependencies [71e61f9]
- Updated dependencies [0968baa]
- Updated dependencies [dfc9b1c]
- Updated dependencies [c6f4d2d]
- Updated dependencies [ad49023]
- Updated dependencies [15c49e0]
  - @ritojs/core@4.0.0

## 3.2.1

### Patch Changes

- Updated dependencies [7da11df]
  - @ritojs/core@3.2.1

## 3.2.0

### Minor Changes

- a3b3a80: `annotationClick` carries `screenBounds`: the box around the clicked annotation's lines on the clicked page, in the same screen coordinates as `imageClick.screenBounds`. With only the `x`, `y` point a popover could not tell how tall the highlight is, so near the top of the page it had to drop below the point and covered the highlight's first line. `x`, `y` stay, the box's top centre.
- b99dcb1: `controller.insertAnnotation(record)` stores a whole annotation record as given (its id, colour, note and timestamps), so a host can undo removing an annotation or editing one. `addAnnotation` only made new records from the selection and the storage adapter was read once at start, so a removed highlight could not come back with its colour and note, and `updateAnnotation` cannot take a note away again. A record with a stored record's id replaces it where it stands; any other goes in creation order, which is paint order, so a removed record put back lies under and over the same neighbours. It is persisted like any change. `useAnnotations()` in `@ritojs/react` returns it as `insert`.
- a50d373: `paintPage` in `ControllerOptions` draws over each page as part of it, as `paintPage` does in `rito_flutter`: a page number drawn there moves with its page through every turn, a paper turn's leaf included, where a web host could only put one in its own chrome outside the page. It is called with a context clipped to the page in layout CSS pixels and the page's index, side, size and margins, with `bookPageIndex` and `bookPageCount` null while only the chapter being read is laid out. `controller.repaintPages()` paints every page again when what the painter draws changes. A painter that throws is reported on the `error` event (source `page-painter`) and leaves the page as the engine painted it.

### Patch Changes

- 041e0e6: The reading canvas no longer shows the browser's focus ring after a key press. The controller makes the canvas focusable so it receives keys, and now also sets its inline `outline-style` to `none`; disposing the controller gives the canvas back the `tabindex` and `outline-style` it had. A host that wants a ring sets the canvas's inline `outline` after creating the controller.
- 0194aec: A highlight spanning paragraphs draws in books whose chapter wraps its paragraphs in one element (a `<div>` around the text). `resolveExactSourceRange` answered `unavailable` (`sourceUnavailable`) for such a range: the paragraphs shared their wrapper's block, so their text ran together with nothing between them and no longer matched the source, where whitespace separates them. Each paragraph now counts as its own, and the text of a selection across them copies with the blank line between paragraphs a browser copies.

  `@ritojs/kit` emits an `error` event (source `native-annotation-geometry`) when the engine cannot place an annotation's range, once for the layout, naming the chapter and the reason; the annotation used to vanish from the page without a word. A range still waiting for its page's layout is not reported.

- 9d05753: Resizing the reader re-lays the page every frame. The whole-book layout started again after every new size and held the session for as long as the book takes (240 ms for a 400-page novel, 1.3 s for an 800-page one), so each size after it waited: dragging a window's edge showed 8 layouts a second for the first book and 1.5 for the second while the window sent 55. `controller.resize()` in `@ritojs/kit` now holds the whole-book layout back until no size has come for 300 ms, and every size of the drag reaches the screen.

  `reader.holdBookLayout()` in `@ritojs/core` is the hold kit takes: it keeps the whole-book layout from starting until the function it returns is called (holds nest), for a host about to ask for layouts in quick succession.

- Updated dependencies [2e9188d]
- Updated dependencies [0194aec]
- Updated dependencies [4586fea]
- Updated dependencies [4805fa0]
- Updated dependencies [9d05753]
- Updated dependencies [6b65eab]
  - @ritojs/core@3.2.0

## 3.1.0

### Patch Changes

- @ritojs/core@3.1.0

## 3.0.0

### Major Changes

- e86a0f6: `reader.getChapterTextIndices()` and the `ChapterTextIndex` / `ChapterTextSpan` types are removed. Nothing in Rito read them since annotation targets, TOC entries and position order moved into the engine, yet every revision commit shipped the whole book's text from the worker to build them. Durable source ranges come from `search()` results, selections and `createAnnotationTarget`. `@ritojs/core-wasm` drops `getChapterTextIndicesAtRevision`, `getChapterTextIndices`, `createRitoCoreWasmReaderChapterTextIndexMap`, the `chapterTextIndices` revision-bundle field and their types.
- b7fd15d: Annotation targets are built and read by the engine, so a highlight stored by one host resolves identically on every other. `AnnotationTarget` is now `{ version: 1, href, sourceRange, quote: { exact, prefix, suffix }, position: { start, end, chapterLength } }`, with offsets in UTF-16 units over the chapter's raw parsed text; the selector objects, `text` context and every Kit-side anchoring helper are removed, and targets in the earlier shape are not read. `ReaderController.addAnnotation()` (and `useAnnotations().add`) now returns a `Promise`: it reads the selection at call time and resolves once `interactions.createAnnotationTarget` has built the target, reporting a failed build on the `error` event (source `'annotation-target'`) instead of rejecting. Stored targets are located by `interactions.resolveAnnotationTarget` — the source range checked against its quote, then the best-context quote, then the stored offsets, then the length-scaled position — and `ResolutionStatus` names that level: `'exact' | 'quote' | 'position' | 'progression' | 'orphaned'`. `@ritojs/core` adds `ReaderAnnotationTarget`, `ReaderAnnotationTargetResolution` and the two interactions.
- 74c6e0c: A custom page-turn effect can paint the frame itself: `paint(scene, frame)` gets the cleared canvas, each page's bitmap and overlay and the length of a CSS pixel in the frame's units (`scene.cssPixel`), for looks such as a curl (`layers` effects keep working and draw through the same scene). `transitionProgress` reports every painted frame of a turn with its progress from 0 to 1, and React adds `useReaderTransitionProgress(controller)`. The turn spring is solved in closed form each frame, so a turn follows the same path at any refresh rate (it was integrated per frame, and on 120Hz displays the default overshot the neighbour by about 4px, showing an empty strip at the edge). The presets are damped at critical or just above (`default` is now 180/27), so turns never bounce past the neighbour or back past the starting page, where there may be no page to show; a released drag hands its momentum to the spring (it was scaled down a thousandfold), bounded so that it cannot carry the turn past its target. The unused `margin` / `spreadGap` controller options are removed.
- 20336ad: `createReader()` opens a book on the reader session protocol, the one the Flutter adapter and the C ABI speak, and the revision runtime it used to run on is removed. A layout — at open and after every change that paginates again — is committed twice: the chapter being read first, laid out alone, so its page is on screen after one chapter's work, then the whole book under book-wide page numbers. `Reader.layoutScope` says which commit is current (`'chapter'` or `'book'`), `onLayoutCommitted` fires for both, and during the chapter commit `pageCount`, `totalSpreads`, `spreads`, `chapterMap` and every page index describe that chapter alone. `@ritojs/kit` keeps its page numbers, progress and navigation book-wide throughout: a turn inside the chapter is immediate, and a turn past its edge or a jump outside it waits for the book and lands there.

  Measured in the demo reader on a production build (headless Chromium, 393×760@3x single page and 1280×860@2x double page, three books, medians): opening a book takes 215–280 ms where the revision runtime it replaces took 540–750 (measured on that runtime as it stood just before its removal); a font-size or font-family change shows its page in 38–90 ms where it took 90–375, and in 170–210 ms where it took 360–670 on a book whose text is nearly all one chapter; page numbers follow the first page by 165–215 ms (320–350 ms on the one-chapter book); page counts match that runtime's.

  Breaking: `Reader.getFootnotes()` is removed — a session answers one note by its key, through `interactions.getFootnote(key)`. A caret from `interactions.textSelection` belongs to the commit that answered it, so a selection made between the chapter commit and the book commit is cleared by the second. `interactions.enabled` no longer turns false for a preview, because there is none. `@ritojs/core-wasm` ships the session runtime alone: the document wrapper, the revision worker and its client, and their types are gone.

- dbd610e: `@ritojs/core` exports the reader and nothing of the session under it. `openBrowserReaderSession()`, `createBrowserReaderSessionCanvasPresenter()`, `RitoReaderError`, `BrowserReaderImageResourceError` and its code, `BrowserReaderCanvasUnsupportedError` and every `BrowserReader*` type are removed from the package's entry. A host built on the raw session had to run its artifact operations one at a time and release every candidate it did not adopt; `createReader()` does both, and is now the browser's one host of the session. An error a reader rejects with still carries the session's `code`.

### Minor Changes

- 372f172: The engine derives `line-height: normal` geometry from the fonts it shapes with, the way Blink derives it — whole-pixel ascent, descent and line gap per font, ruby annotations stacked on normalized em heights, super/sub spans on their LayoutUnit shift — so every host lays out the same lines. The browser reader no longer measures metrics with the DOM, injects them or reflows to converge on them. A character no registered face covers keeps the advance shaping gives it instead of a measured system-fallback width. `@ritojs/core-wasm` drops `takeHostLineMetricRequests`, `setHostLineMetrics` and their types, and the reader diagnostics hook drops `hostLineMetrics`, `unmetHostLineMetricRequests` and `hostLineMetricsEpochs`.
- 0100fb2: `reader.interactions.tocEntryAtPosition({ href, point })` names the TOC entry a source position reads under (the last entry, in TOC order, whose target is at or before it, decided on the source alone — for a stored highlight's or bookmark's chapter), and `reader.interactions.compareSourcePositions(first, second)` orders two source positions in reading order (`-1`, `0` or `1`). Both are the engine functions a native host calls through `rito_resolve_navigation`, so every host answers alike. `ReaderSourcePosition` joins the public types.
- 664d0d8: Fonts resolve the way CSS resolves them against installed fonts, and paint draws exactly the face that shaped each run. A named family is the publication's `@font-face` family of that name, else the host face of that name; a generic (`serif`, `sans-serif`, `monospace`, `system-ui`) is the host faces of its role, language-neutral faces first, then those tagged for a language with the content's own `lang` ahead of the rest; every host face follows as the fallback, serif first. Shaping runs under the content language, so `locl` applies as in the browser. Every text, ruby and marker run now names one face by its alias (a run shaped across faces paints once per face), publication faces register under a per-file alias with their `@font-face` weight and style, and pinned faces report their own weight and slope, so the platform synthesizes bold or italic exactly where CSS would. Artifacts list the pinned faces they paint with (`rito-host-font:<sha256>` hrefs, readable through `readResource`), so a reader-session host registers every face it needs from the artifact alone. New: `reader.fonts()` returns the font catalog (host and publication families with role, language and faces) to build font choices from; `addFontFaces` and `removeFontFaces` change the host faces while a book is open (a system font, an imported file) and lay it out again; `unresolvedFontFamilies` names what a `font-family` list would skip, and the kit controller reports such names from `setTypography` as an `error` event with source `font-family`. The same operations exist on the Flutter session (`fontCatalog`, `addFontFaces`, `removeFontFaces`, `unresolvedFontFamilies`) and the C ABI (`rito_font_catalog`, `rito_unresolved_font_families`, `rito_add_host_font_faces`, `rito_remove_host_font_faces`).
- 4881b82: Page turns separate physics from presentation: the spring, the drag, the commit decision and the rubber band are shared, and an `effect` decides what is drawn — `'slide'` (default), `'cover'` (later pages slide over earlier ones with a shadow, 24 CSS px wide on every display, that fades as its sheet leaves the frame), `'fade'` (cross-fade) or `'none'` (instant), or a custom `TransitionEffect` returning the layers to draw. `springPresets` (`default`, `snappy`, `gentle`) tune the spring; `configureTransition` changes either live; while the system asks for reduced motion turns cross-fade unless `respectReducedMotion: false`. `transitionStart` / `transitionEnd` now have one owner: every start is answered by exactly one end, and `transitionEnd` carries an `outcome` (`committed`, `cancelled`, `interrupted`) — a relayout or a jump during a turn ends it as interrupted instead of leaving it open. React adds `useReaderTransition(controller)` → `{ isTransitioning, direction }`. How a turn moves is replaceable too: `physics` in the transition options (or on an effect) decides how far a finger carries the turn (`travel`), how the ends of the book resist (`resist`), whether a release turns the page (`lands`) and the motion that carries it to rest (`settle`), which also says when the turn is over. A frame tells an effect what is moving the turn (`phase`), how fast (`velocity`) and where the finger took hold and where it is (`touch`); a scene says where the pages are bound (`spine`), and a page's `version` changes whenever it is painted again.
- ed29e98: When another turn cuts into the paper turn, its leaf is kept: turned back, the same leaf slows, stops and comes back; turned on, it carries on down by itself while the next lifts, several in the air at once and none through another; a finger takes a leaf in the air by the point it touched. `TransitionPhysics.begins` says where a turn that cuts into another begins, and a `TransitionPage` says which `spread` it is.
- 2c51aec: An effect may have a `prepare()`, called when it is set: the paper turn hands the GPU its programs there without waiting, so the first frame of the first turn does not compile them, and a turn begun before they are compiled is drawn as `cover` to its end. On displays of two device pixels or more to a CSS pixel its canvas is not multisampled, which took a third of every frame, and a leaf's edge is softened in the shader.
- db334f0: `createPaperTurn()` turns a page as a leaf of a book. The leaf stays bound at the spine, bends round a cone as it lifts — arched in the air, the corner it is taken by leading — swings over the spine and comes down on the far side edge first, the arch settling after; paper bends without stretching, and the leaf is never folded. Under a finger the point taken hold of stays under it; turned by a key or a call it is off at once and lands softly. It is drawn with WebGL in three dimensions, seen from above the spread, and one light serves the leaf's shading and its shadow: the lamp's shadow is found as percentage-closer soft shadows are, sharp where the leaf meets the page and soft where it stands high above it, the room's light, which is most of it, dims where the leaf hides the sky, though little, for the paper that hides it is lit itself and hands most of that light back, a sheet lets through the share of light office paper does, and by the spine the leaf's shade runs on into the page beside it and fades there, as it does where pages are bound together. With two pages a spread the leaf carries the next page on its back; with one page a spread the page is curled over on itself instead, peeled back from its outer edge or a corner round a soft roll, its radius about an eighth of the page's width, its back white with its print showing through, the edge of the paper turned over coming to the finger and staying under it wherever the finger came down, and the page turning when it is let go unless the finger had brought it back. A frame's `touch` says where the finger had carried the turn farthest (`farthest`), and a release says where the pages are bound (`spine`). It is an effect that brings its own physics, built on the same `paint`, `physics`, `touch`, `spine` and `version` every application can use, and where WebGL is not to be had it paints the built-in `cover`. In the demo on an Apple M3, a turn by key took 0.37 s at two pages a spread and 0.21 s at one, a frame of it 0.5–0.7 ms of script at the median (0.8–1.2 ms at the 95th percentile; the first frame of the first turn, which uploads the pages, 12–73 ms over four runs), turns ran at the display's 60 frames a second, and the last frame of a turn matched the page at rest.
- 36ac339: `controller.position` is the reading position last published by `positionChange` (null until the first one resolves). `useReadingPosition` starts from it and follows the controller: a new book no longer shows the previous book's position until its first `positionChange`.
- 434bbfa: A publication can be opened from shards instead of a whole EPUB. `rito-pack` splits a book into a skeleton (every chapter, stylesheet, font and navigation file, the file table and every image's intrinsic dimensions) and one content shard per image, audio or video file, each deflated when that makes it smaller and optionally sealed with per-shard XChaCha20-Poly1305 keys. The whole book lays out from the skeleton alone (a median of 7% of the archive on the test corpus), so opening, page numbers, the table of contents, search and turning behave exactly as for the EPUB; only painting an image waits on its shard. `createReader` and React's `load` accept a `ReaderShardedPublication` (`{ skeleton, key?, loadShards }`) wherever they accepted an `ArrayBuffer`: the engine names an image's shard the first time it is read, the client loads it through `loadShards`, hands it to the worker and retries the read. While the reader is idle, the client also supplies image shards ahead of need, nearest the chapter being read first, one at a time and only while no other call is in flight. Engine errors gain the `resource-pending` code with `pendingShards`; a page is prepared without waiting for its images, so it paints at once, and an image whose shard has not arrived is read, and repainted, as soon as the shard is in.
- 862baf2: A page turn cut into by another turn or by a finger no longer jumps: the turn in flight is settled at once and its picture carries on, the next turn beginning where the page is and as fast as it moves, with every built-in effect; a finger takes a moving page once it starts to drag, a release is judged by how far the finger carried the turn (`TransitionRelease.from` says where it took it), and a step by key during a turn that is going back is one spread, not two.

### Patch Changes

- 1246015: `Reader.findActiveTocEntry` and the TOC targets behind `findPage`/`resolveTocEntry` now come from the engine's source-locator resolution, so an entry whose fragment repeats an id from an earlier chapter, points at an inline element or at an empty `<a id/>` marker is placed where following it lands instead of being dropped; previously such entries never highlighted. The engine also decides each page's active entry itself (the last entry, in TOC order, whose target is at or before the page) and the browser binding only looks it up. Resolving a locator no longer builds a chapter's page artifacts unless the selector needs source positions, which takes TOC placement on a 730-page book from about 850 ms to under 3 ms.
- 2fa5498: A reader keeps a bounded log of what it asked its session and what it was answered — each request with its duration and outcome, each layout commit, each warning, and a request still unanswered shown as pending — so a report of something going wrong can carry it. `__ritoReaderDiagnostics.log()` returns it; bytes and long lists are shortened to their sizes and strings to 96 characters, so an entry can carry up to that much of a footnote, a selected range, an annotation's quote or a search query.
- 7d8ae3e: The browser worker allows as many live artifacts as the engine (six; it was four), and the worker client holds a call made while it is busy instead of refusing it.
- 20336ad: A page turn's first frame only composites. A page buffer is now rastered when it is painted (a canvas records its drawing calls and rasters them when first read as an image, which used to be the turn's first frame), a neighbouring spread is painted into its buffer when its content arrives instead of only once after the previous turn, and the accessibility mirror is rebuilt once the reader is at rest on a spread — after the frame that shows it and after a turn onto it has ended — instead of laying out two pages of text in front of that frame. On a 1280×860@2x double page the first frame of a turn follows the key by 19–25 ms where it took 29–34. A key a widget on the page has already handled (a slider stepping on an arrow key) is no longer taken as a reader shortcut, and search results are found again in a layout that replaces the one they were found in.
- Updated dependencies [e86a0f6]
- Updated dependencies [b7fd15d]
- Updated dependencies [372f172]
- Updated dependencies [0100fb2]
- Updated dependencies [1246015]
- Updated dependencies [f68344a]
- Updated dependencies [664d0d8]
- Updated dependencies [3acb230]
- Updated dependencies [2fa5498]
- Updated dependencies [20336ad]
- Updated dependencies [dbd610e]
- Updated dependencies [7d8ae3e]
- Updated dependencies [434bbfa]
- Updated dependencies [20336ad]
- Updated dependencies [01bd730]
  - @ritojs/core@3.0.0

## 2.1.0

### Minor Changes

- 95267a8: `ReaderController.hitTestContent({ clientX, clientY })` answers synchronously whether interactive content sits under a point and which kind (`'link'`, `'footnote'`, `'image'`, `'annotation'`, or `null`), with no payload and no side effect. A host that must decide on `pointerup` between a page turn and the content could not get that answer before: only `linkClick` is raised synchronously, `footnoteClick` waits for the footnote read and `imageClick` for the image blob, and turning the page first then undoing it advances the content-interaction generation, which disowns the in-flight image request and revokes its blob so `imageClick` never arrives. The query reads the same resolution the click dispatcher runs, in the same priority order, so it predicts the event a click would raise — a pending footnote reports `'link'`, and a point where a click would be dropped reports `null`. `ReaderClientPoint` and `ContentHitKind` join the public types, and `SelectionClientPoint` is now an alias of `ReaderClientPoint`.

### Patch Changes

- @ritojs/core@2.1.0

## 2.0.0

### Major Changes

- 9c981a8: Layout options the engine never acted on are removed instead of being accepted silently: `ReaderOptions.lineBreaking` and `Reader.setLineBreaking()` (one line breaker exists; `'optimal'` always laid out as greedy), `ReaderOptions.paginationPolicy` and the `PaginationPolicy` type (widow/orphan control comes from the book's CSS), and `LayoutConfig.textMeasurement` (shaping is always font-aware). The browser host no longer measures Canvas glyph advances or re-paginates when those measurements change; the engine shapes with the pinned faces and the publication's `@font-face` fonts only, so every such re-pagination produced identical pages. `@ritojs/kit` and `@ritojs/react` drop the `setLineBreaking` action and its `lineBreaking` model field.
- 0dfd1d8: Every `V1` suffix leaves the API. The repository never carried a second version of any of these types, and the one number that does move (the reader protocol version, now 5) proved the suffix meaningless. `openBrowserReaderV1` is `openBrowserReaderSession`, `createBrowserReaderV1CanvasPresenter` is `createBrowserReaderSessionCanvasPresenter`, `RitoReaderErrorV1` is `RitoReaderError`, and every `…V1` type on the public entry drops it. The reader session protocol's own modules and files carry `reader-session` where they carried `reader-v1`, so the session protocol and the revision worker no longer share a prefix. Only two places still name a version: the wire magic tags, whose trailing digit is the format number a decoder checks, and the numeric protocol and format version constants themselves.
- e7438ed: `Reader` drops its fabricated page model. `Reader.pages` and the `Page` type are removed: the engine owns page content and geometry, and the projection carried an empty `content` array and a copy of the layout page size. `Spread` is now the engine's navigation record, `{ index, pageIndexes, leftPageIndex, rightPageIndex? }`, instead of a wrapper around fake pages; `Reader.spreads`, `totalSpreads`, `findSpread()` and `findPage()` keep their signatures on that shape, and `Reader.pageCount` is added. `Reader.measurer` and the `TextMeasurer`, `TextMetrics`, `MeasurePaint` and `FontShorthand` types are removed: measurement lives in the engine and the stub measured a fixed 8px per character. `Reader.pagination` and `ReaderIncrementalPagination` are removed: every revision is laid out complete in one step, so `complete` was always `true` and `ensureSpread()` only compared an index against `totalSpreads`.

  In `@ritojs/kit`, `buildHitMap` and `resolveAnnotations` leave the entry point together with the page/hit-map path they served (the synchronous selection engine, link and hit maps, the page-walking accessibility mirror source, and the page-text search index): selection, clicks, search highlights, annotations, and the accessibility mirror read `reader.interactions`, `createController` throws when `reader.interactions.textSelection` is missing, and `ReaderController.pages`, `paginationComplete`, `selectionRange`, `selectionChange.range`, and `ResolvedAnnotationSegment.range` are removed. Growth navigation is removed with it (the pending-growth navigation state, `ensureSelectionSpread`, and the retry of a queued TOC target on layout commit): a target beyond `totalSpreads` is out of range. In `@ritojs/react`, `useSelection()` no longer reports `range`, and `useRitoReader().spreads` is the navigation record.

- 05bbb1d: Every revision is complete the moment it is created, and the public types now say only that: a revision summary is `{ revisionId, revisionVersion, layoutKey, pageCount, spreadCount }` (a chapter-local one `coordinate`, `localPageCount`, `localSpreadCount`) with no `status`, `knownExtent` or `finalExtent`; `createRevision` returns that summary and `createChapterLocalRevision` returns `{ revision, target }` in a mutation result keyed `created`. Reader protocol v1 moves to version 5: `BrowserReaderArtifact` drops `terminalExtent` (every whole-book artifact carries `bookPageIndex` and `bookPageCount`), adjacent availability is `'available' | 'chapter-boundary' | 'terminal'`, the search response drops `scopeComplete`, and a `complete` background advance carries no artifact because the first publication candidate already carries the book page count. Hosts decoding the wire by hand must move their version gate to 5.

### Patch Changes

- Updated dependencies [9c981a8]
- Updated dependencies [5755997]
- Updated dependencies [0dfd1d8]
- Updated dependencies [e7438ed]
- Updated dependencies [05bbb1d]
  - @ritojs/core@2.0.0

## 1.0.1

### Patch Changes

- Updated dependencies [a000e28]
- Updated dependencies [feb6d09]
- Updated dependencies [feb6d09]
- Updated dependencies [5db2dba]
- Updated dependencies [a000e28]
- Updated dependencies [5db2dba]
  - @ritojs/core@1.0.1

## 1.0.0

### Major Changes

- 44ace14: The fragment engine is now the only pagination pipeline, and misconfiguration fails loudly.

  Breaking changes in `@ritojs/core`:
  - `createReader` now **requires** `pinnedFontPolicy` with at least one face. The engine shapes
    text with those exact font bytes; without them it previously fell back to the legacy pipeline
    and silently rendered something else entirely. A missing or empty policy now throws at open.
  - The `experimentalFragmentPagination` option is **removed** (it briefly existed as
    `fragmentPagination`). The fragment engine is always on; the legacy pagination path and its
    demo kill-switch URL (`?fragmentPagination=0`) are gone. Its output was never pixel-accurate
    and a fallback that lands on a broken rendering is a trap, not a safety net.
  - The 0.13 compatibility subpaths (`@ritojs/core/web`, `/advanced`, `/selection`, `/search`,
    `/annotations`, `/position`, `/a11y`, `/dom`) are **removed**, together with the root
    `loadEpub` export. Migration:
    - `createReader`, `Reader`, `ReaderOptions` — import from `@ritojs/core` (same signatures).
    - `buildHitMap`, `resolveAnnotations`, `AnnotationRecord`, `AnnotationRecordPatch`,
      `RecordStorageAdapter`, `ReadingPosition`, `parseReadingPosition` — import from
      `@ritojs/kit` (their production home; `buildHitMap` accepts `reader.pages` pages directly).
    - `loadEpub` (data-level parse/validate without a canvas) has no replacement yet; validate by
      opening a reader, or stay on 0.13 for that single call until a data-level oracle ships.
  - Bounded revisions paginate the whole book in one step on the fragment engine, so the
    continuation-drain worker protocol (and its release-protocol e2e) is retired. Progressive
    per-chapter publication is planned on top of the fragment page table.

  `@ritojs/kit` additions and fixes:
  - `buildHitMap` and `resolveAnnotations` are exported from the package root.
  - Page-turn springs settle at the 0.13 thresholds again (sub-pixel and essentially stationary);
    a coarser settle cut had every turn end with a visible snap instead of the eased landing.

  Known limitations of the fragment engine in this release:
  - `setTypography({ fontFamily })` does not change the rendered faces: the pinned
    fallback chain is applied in policy order rather than by generic role, so the
    first face keeps serving every glyph. Hosts that offer a font choice should
    open the reader with a pinned font policy containing the chosen faces
    (the pattern the Flutter reader uses).
  - `search()` finds matches and navigates to them, but reports its sources as
    unavailable; callers fall back to `getChapterTextIndices()` for durable
    ranges. Exact source range resolution itself works, including across
    soft-wrapped lines.
  - Durable source-locator projection (exact reading-position persistence and
    restore, search-result highlight painted from a committed source range,
    internal-link growth past the known extent) resolves unavailable pending
    the fragment source-locator cutover; page-index based persistence keeps
    working in the meantime.

- 244ada2: Replace the public TypeScript reader runtime with the Rust/WASM-backed native core, move the old
  TypeScript engine behind a source-only parity oracle, and migrate Kit and React to the root Reader
  contract. The public core package now ships its WASM runtime internally instead of exposing legacy
  implementation subpaths. Kit reading positions now persist native source locators, and
  `ReaderController.goToPosition` returns a Promise while resolving them through an atomic
  Reader-owned revision transition. Exact revision bundles, search, footnotes and chapter text
  indices now cross both in-process and Worker transports, and Browser frame/resource/search/release
  operations bind the complete revision version in preparation for bounded incremental pagination.
  Bounded sessions now publish a slim exact-version presentation without cumulative footnote or
  chapter-text payloads, can grow directly to a durable source locator, and can explicitly drain to a
  complete revision. Locator transport echoes its normalized request, and recoverable locator/frame
  reads fail only their target instead of releasing a healthy session.
  Native text ranges now span exact retained flows within a chapter, preserve native line and block
  separators, survive reflow through durable source ranges, and expose TOC-backed destination labels
  for internal-link previews. Production Reader gestures retain their anchor while reversing direction
  and preserve the latest valid in-flight drag result when pointer release lands outside text or races a
  cancelled exact-read response.
  Rust-authoritative ICU word and retained-flow paragraph selection now power mouse double/triple click,
  repeated-click drag, and touch long press while preserving exact cross-page source ranges.
  Released native selections now survive asynchronous image/frame content repaints. Candidate revisions
  calibrate browser font advances and exact-size vertical font boxes before becoming interactive, so
  caret/highlight geometry matches native selection without shrinking the forgiving line-height hit area.
  Captured touch handles can now grow an unpublished bounded spread and continue across the appended
  revision through an atomic stable-prefix caret-to-point operation; replacement layouts still invalidate
  the selection, and stale growth cannot supersede a newer navigation or layout intent.
  Primary mouse/pen and touch long-press selection drags now use the same exact gesture lease to dwell
  across already-published or lazily appended spread edges, replay through the new coordinate projection,
  retain precise copied text after immediate release, and suppress target activation after a physical turn.
  Every physical selection press now claims one latest-input barrier before resolving coordinates, cancels
  older spread/locator/portable-position work without invalidating a stable reading position, and passes the
  same claim to derived mouse semantics or the delayed long-press instead of letting them reclaim ownership.
  Canvas-focused keyboard selection now uses an atomic Rust fixed-anchor movement contract for physical
  characters, platform-specific word and paragraph boundaries, sticky visual lines, line edges and
  same-chapter edges. Serialized Kit commands retry append-staled reads, preserve collapsed caret continuity,
  fail closed when a newer input or navigation owns the surface, and grow/reveal a lazy chapter tail without
  dropping the retained highlight.
  The locale-aware ICU auto data increases the release WASM by about 2.5 MB raw (1.9 MB gzip) and
  37 initial memory pages; this preserves Chinese, Japanese, Thai, and locale-tailored word behavior.

### Patch Changes

- Updated dependencies [cd79681]
- Updated dependencies [8483656]
- Updated dependencies [44ace14]
- Updated dependencies [244ada2]
- Updated dependencies [44ace14]
  - @ritojs/core@1.0.0

## 0.13.0

### Minor Changes

- d4d14e6: Harden EPUB loading and footnote HTML, fix pagination/typography/render/interaction correctness, bound resource caches and ZIP/image work, add strict DOM-free XML parsing and the stable core integration boundary, and make theme/lifecycle cleanup reliable across Core, Kit, and React.

### Patch Changes

- 58950f2: Accept legacy HTML-style void elements such as `<br>` and `<img>` in EPUB XHTML
  while preserving strict XML failures for other malformed markup.
- 9af6efe: Avoid quadratic line-breaking work when EPUB chapters contain very large flat text blocks or
  thousands of forced line breaks.
- Updated dependencies [d4d14e6]
- Updated dependencies [58950f2]
- Updated dependencies [9af6efe]
  - @ritojs/core@0.13.0

## 0.12.1

### Patch Changes

- Updated dependencies [9c1688b]
- Updated dependencies [9c1688b]
- Updated dependencies [9c1688b]
  - @ritojs/core@0.12.1

## 0.12.0

### Minor Changes

- bf99147: Add reader typography initialization, restore-safe position persistence, annotation click coordinates, and jump navigation.
- 82a637c: Add source-anchored reading positions with restore-safe layout projection.

### Patch Changes

- Updated dependencies [bf99147]
- Updated dependencies [82a637c]
  - @ritojs/core@0.12.0

## 0.11.0

### Minor Changes

- fe48b60: Add the internal reader runtime foundation: revision-scoped protocol contracts,
  reader-session orchestration, frame building, locator/search/footnote/resource
  commands, worker-neutral transports, resource transfer lifecycle, and native
  reader architecture/UI planning docs.

### Patch Changes

- Updated dependencies [fe48b60]
  - @ritojs/core@0.11.0

## 0.10.0

### Minor Changes

- 89e3441: Split core into a platform-neutral display-list API and a Web Canvas preset entry.

### Patch Changes

- 897cbfa: Fix float clearing to use CSS float margin boxes.
- e798c67: Refactor tag defaults into the UA cascade and fix none border layout
- 49ab16d: Fix forced-break line alignment and KP inline run merging.
- Updated dependencies [897cbfa]
- Updated dependencies [e798c67]
- Updated dependencies [49ab16d]
- Updated dependencies [89e3441]
  - @ritojs/core@0.10.0

## 0.9.0

### Minor Changes

- 5313906: Add runtime line-breaking configuration so readers can switch between greedy and optimal pagination.

  Fix greedy line breaking so English hyphenation does not cross into adjacent CJK text, preventing mixed Latin/CJK runs from being split and over-justified.

  Fix Canvas text spacing reset and hit testing so mixed Latin/CJK text, brackets, and selections stay aligned after rendering letter- or word-spaced content.

### Patch Changes

- Updated dependencies [5313906]
  - @ritojs/core@0.9.0

## 0.8.0

### Minor Changes

- 424acd3: Add Unicode-aware CJK and mixed-script line breaking with CSS line-break, word-break, text-justify, and inherited language support.

### Patch Changes

- 7e6844d: Fix custom-font title centering and honor body bgcolor page backgrounds during pagination.
- Updated dependencies [424acd3]
- Updated dependencies [7e6844d]
  - @ritojs/core@0.8.0

## 0.7.3

### Patch Changes

- e37770a: Refactor layout, render, and reader internals to reduce lint complexity while preserving rendering output.
- Updated dependencies [e37770a]
  - @ritojs/core@0.7.3

## 0.7.2

### Patch Changes

- 2796283: Fix search navigation state updates when jumping to a distant result. Far search jumps now emit spreadChange so reader state stays in sync after skipping animated navigation.
- Updated dependencies [2796283]
  - @ritojs/core@0.7.2

## 0.7.1

### Patch Changes

- f4b520d: Fix controller render-scale initialization to avoid canvas resize flicker when reloading a book.
- Updated dependencies [f4b520d]
  - @ritojs/core@0.7.1

## 0.7.0

### Minor Changes

- 570f326: Add per-property force flags and null-clear semantics to `setTypography`.
  - `lineHeightForce` / `fontFamilyForce`: when `true` and the corresponding value is set, the override is rewritten onto every element during pagination, bypassing element-level CSS (e.g. `p { line-height: 1.3em }`). When `false` (default), the override only cascades from body and element-level rules still win — preserves previous behavior.
  - Value fields (`fontSize`, `lineHeight`, `fontFamily`) now accept `null` to explicitly clear a previously-set override and fall back to the book's natural value. `undefined` continues to mean "no change".

  Existing callers that pass values or `undefined` continue to work unchanged.

### Patch Changes

- Updated dependencies [570f326]
  - @ritojs/core@0.7.0

## 0.6.0

### Minor Changes

- Prepare the public release surface for the Rito packages.

  This release removes worker pagination from the core package, fixes controller and React lifecycle issues found during prepublish review, and adds package-level documentation plus release metadata for the public packages.

### Patch Changes

- Updated dependencies
  - @ritojs/core@0.6.0

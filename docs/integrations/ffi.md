# Direct FFI integration

For hosts that are neither web nor Flutter (React Native, native apps,
game engines): bridge the engine through its C ABI directly.

## What you consume

- **`crates/rito-ffi`** — build it yourself from this repository
  (`cargo build --release -p rito-ffi` → `librito_ffi`). The crate is
  not published to crates.io and no prebuilt binaries are distributed;
  pin a commit of this repository and rebuild when you move it.
- **`crates/rito-ffi/include/rito_ffi.h`** — the ABI contract. Every
  function, status code, ownership rule, and the cost model live in its
  comments; treat it as the reference, not this page.
- **Wire messages** — requests and responses cross the ABI as
  length-framed binary messages (`RITOREQ1`, `RITOART1`, `RITONAV1`, …);
  an artifact embeds its page's `RITODL1` buffer. If you hand-write a decoder, you own keeping it in
  lockstep with the engine commit you build (see below).

The engine, its wire encoding, and your decoder must always come from
the same commit. There is no cross-version wire compatibility
guarantee inside a major protocol version: fields are appended as the
paint domain grows, and a stale decoder misreads the byte stream.

## Non-negotiable contracts

- **Pinned font policy is required.** Chapter-local pagination shapes
  with pinned faces only — an open without a pinned font policy fails
  closed. This is what makes page N the same page on every platform.
- **One-pass cost model.** Opens, seeks, and cross-chapter turns build
  the whole target chapter in one call. There is no window pumping and
  no cooperative-retry loop for an exact target, and `RITOREQ1` /
  `RITONAV1` carry no work budget. A backward cross-chapter turn lands
  directly on the previous chapter's final page.
- **Open locators are treated as persisted data.** A saved source point
  or anchor that no longer resolves degrades to the locator's
  progression, then to the chapter start, and an href that names no
  chapter of the book opens it at its start; `matchedBy` on the artifact
  reports what actually resolved, book start (5) when nothing did. An
  open never fails on its locator. A later `rito_request_artifact` whose
  href names no chapter does fail, leaving the reader where it is.
- **Candidates are invisible until adopted.** Every foreground result
  is a candidate; commit it through
  `rito_adopt_foreground_candidate` with the compare-and-swap
  expectation, exactly as the header describes.
- **Taps resolve against a page's hits, not its paint commands.** An
  artifact carries its pages' index and size only; what a page holds —
  its hits, semantic outline, text and text runs — is read with
  `rito_read_page` (one `RITOPGR1` message) when the host first needs it,
  the way a browser hit-tests the fragments it painted when a pointer
  arrives. A page's hit entries are the engine's account of links, note
  anchors and images, already in display-list space, and each says what
  it is: plain text, a link, an image, a footnote reference, or a
  footnote reference whose definition is not indexed yet. A link carries
  where it lands as a locator (absent for an external address) and the
  TOC label of that destination when it has one; a footnote reference
  carries its canonical key. Do not classify a target from its href —
  the engine is the only classifier, and a browser reader shows the same
  answer. Resolve in hit order — text runs, then block-level link boxes,
  then images — so a link wrapping an image resolves as the link;
  `RitoHitResolver` in `rito_flutter` is the reference. Text and ruby runs
  still carry their link `href`, and no paint primitive carries `alt`;
  neither is the hit surface.

- **A stored highlight is projected by the engine, not rebuilt by the
  host.** Persist what a range _is_ — the manifest href plus the
  source-tree node paths and UTF-16 offsets of its endpoints — and ask
  `rito_resolve_exact_source_range` where it lands now. Do not try to
  derive that from an artifact's hits: a run's mapping back to its
  source node is piecewise (collapsed whitespace leaves gaps, and a run
  split at a space shares its seam offset with the next run), the hit
  entries carry no source offsets, and a range start and a range end
  resolve a seam differently. The call also checks the text it landed
  on against the range's own source text, so an anchor whose text has
  since changed reports unavailable instead of painting over unrelated
  words. `rito_get_text_range_geometry` remains the op for a range you
  already hold in page coordinates.
- **Selection runs through the engine, exactly as on the web.**
  `rito_resolve_text_interaction` answers the five queries a browser
  reader runs (`RITOTIQ1` → `RITOTIR1`): the caret at a point, the range
  between two carets (a dropped handle), a kept caret extended to a
  point (a moving handle or a character-wise drag), the range two points
  span widened to words or paragraphs, and a caret movement by
  character, word, line, paragraph or chapter edge. Points and geometry
  are in the artifact's display-list space; a caret address names the
  revision behind the artifact it came from, so reuse it only with
  artifacts of that revision. Word boundaries come from the engine's
  segmenter, so CJK text selects words the same way it does in a browser.
- **Annotations are stored as the engine writes them.**
  `rito_resolve_annotation` (`RITOANQ1` → `RITOANR1`) builds the target
  for a selection's source range and locates a stored one, both as the
  engine's canonical JSON — persist those bytes as they are. Locating
  runs the cascade every host runs (the source range checked against its
  quote, then the best-context quote, then the stored offsets, then the
  length-scaled position) and returns the target re-anchored where it
  landed; project that through `rito_resolve_exact_source_range` to paint
  it.
- **Reading positions are the engine's answer.** `rito_resolve_navigation`
  (`RITONVQ1` → `RITONVR1`) names the TOC entry a page or a source position
  reads under (by its `toc_id`), places a stored locator in an artifact's
  revision (the page, whether this artifact draws it, or that its chapter
  is not laid out), and orders two source positions in reading order. Use
  it for chapter titles, bookmark checks and turn direction rather than
  matching hrefs or comparing node paths yourself.
- **A typography override says how far it reaches.** The layout a
  `RITOREQ1` request carries has a line-height and a font-family override,
  each with a force flag. Forced, the override outranks the publication's
  own declarations everywhere. Unforced, a rule the book wrote for an
  element keeps its value and only text that inherits takes the reader's —
  a title or an icon span the author gave a face keeps it.
- **Changing what a book's CSS asks for is a user stylesheet's work.** The
  engine lays a book out as its CSS asks, as a browser does. The layout's
  last field is an optional stylesheet of the host's own, cascaded with user
  origin: a declaration marked `!important` outranks the publication's, any
  other yields to it.
- **A revision's page table is one query, and any spread of it one call.**
  The layout query of `rito_resolve_navigation` returns the page table of
  the revision behind an artifact: its spreads (left page, and the right
  page when two are drawn), the pages of each chapter it lays out (by
  spine index, both ends included), the page each TOC entry lands on and
  the entry every page reads under. A page shown from a fresh request is
  laid out with its chapter alone, so the table covers that chapter and
  counts pages from zero; once the whole book is adopted it covers the
  book and its pages are book pages. `rito_peek_spread` (`RITOSPQ1` →
  `RITOART1`) publishes the spread at any position of the table without
  layout work or a foreground effect, and
  `rito_commit_peeked_artifact` makes it visible — a jump inside the
  current revision costs what a turn costs.

## Fonts

`rito_font_catalog` returns a `RITOFNT1` message listing every family a
`font-family` list can name (host faces by their name-table family, then the
publication's `@font-face` families, each with role, language and faces);
`rito_unresolved_font_families` returns, as `RITOFNN1`, the names in a list
that nothing answers to. `rito_add_host_font_faces` adds faces (the same
descriptors as an open; a face may share its role and language with another)
and `rito_remove_host_font_faces` removes them by SHA-256. A change applies to
the next request: published artifacts keep their layout. Every artifact lists
the faces its runs paint with, pinned ones included under a
`rito-host-font:<sha256>` href readable through `rito_read_resource`, so a host
registers exactly what it draws from the artifact alone.

A publication face a host cannot load — its font decoder refuses the bytes,
or the platform takes no such format — must not stay in the layout: a run is
measured with the face it is shaped with, so text painted with a fallback
would sit in boxes sized for another face. `rito_mark_font_family_unavailable`
marks such a face by the family its artifact lists it under (or the family it
declares). Like a face added or removed, the mark applies to the next request,
and it lasts for the session: paint the artifact in hand with a fallback, mark
the family, and request the page again.

## Page turns

The motion of any page turn is the engine's (`rito_turn_motion_*`): the
finger while it holds the turn, the release that decides it, the spring
that carries it to rest, a pull against the end of the book and a turn
another cuts into. A host feeds it the finger and the frame's seconds on its
UI thread and draws what its state says; the header lays out the numbers.
Wherever the built-in rules decide, the host may pass its own physics'
answer instead — a stretched pull, a release's outcome, where a turn that
cuts in begins, and a motion it carries to rest itself — so physics of its
own stay in its own language.

The paper turn's model (`rito_paper_turn_*`) moves by numbers a host may set
(`rito_paper_turn_new`'s or `rito_paper_turn_configure`'s motion, null for
the defaults `rito_paper_turn_default_motion` writes).

## Keeping a hand-written decoder honest

The Dart decoder in `packages/rito_flutter/lib/src/protocol/` is the
reference implementation of the wire reader and is updated in the same
commit as any engine-side encoding change. When you bump your pinned
commit, diff that directory (and `render/commands/reader_wire/` on
the Rust side) against your bridge.

`RITODL1` is written at format version 3 only: the device-resolved
primitive list the engine lowers every frame to (the byte layout is in
[Wire Format](../development/wire-format.md)). The header carries the
render ratio (u32 format version, f64 ratio, u32 primitive count), every
coordinate is a device pixel on the grid the host rasterizes, and the
opcodes are state, transforms, clips, fills, strokes, shadows, images and
image fallbacks plus text and ruby runs. Text and ruby runs are the exception to the
device grid: their lengths stay in CSS pixels and a host draws them under
a `scale(ratio)` transform, because glyph rasterization follows the CSS
font size (a synthetic-bold run drawn at the device size on the device
grid rasters different ink from the browser's). A run carries only glyph
paint — font, colour, text shadows: its inline box (background band,
padding, border edges) and its decoration line arrive as fill and stroke
primitives around it, and its letter and word spacing are already in its
cluster origins. Every run carries cluster origins (UTF-8 byte offset
into its text, absolute CSS x and y — its alphabetic baseline, for a
text run and an annotation alike) with spacing, justification and the
browser's fixed-point advances already applied: a host draws the text
from each origin up to the next as one string at that origin, with its
own spacing off, and never places a glyph itself. A cluster the one
before it reaches by its bare glyph advance (no spacing, justification
or kerning added, the same face, left to right) is flagged `joins` and
drawn inside the string started before it. An outside list marker is such a
run: the engine shapes the marker string, sizes its box on the layout
grid and sends the box's left edge and cluster origins. A ruby
annotation arrives the same way: the engine distributes it over its base
by the computed `ruby-align` — along a horizontal base or down a
vertical one. A vertical column arrives as runs of upright glyphs
stepped down the column, its corner marks shifted, and each rotated mark
as its own run under a quarter-turn transform primitive about its em
center. Every raster decision for blocks and inline
boxes — border bands and dash cadences, rounded rings, box shadows,
background sizing and tiling, decoration lines — is resolved in the
engine on the CSS grid and scaled last; a host blits paths, draws
images, and rasters glyphs at the origins it is given.
The Rust encoder (`reader_wire/encode/lowered.rs`) and the Dart
decoder (`protocol/primitive_decoder.dart`) are the reference;
`packages/rito-core-wasm/tests/fixtures/reader-session-primitive-list.hex`
holds bytes the live encoder wrote for one of every primitive, and a
Rust test keeps it in step. Format 1, the semantic display list, is no
longer written; a decoder rejects it by its version field.

Wire changes landed with vertical forms (reader protocol version 9):

- Artifacts and publications stamp protocol version 9; a decoder pinned
  to 8 must move with it.
- Each font record of an artifact carries, after its byte length, a
  count of OpenType feature settings and, for each, its tag (a string)
  and value (`u32`). A record with features is a variant of a face: the
  same bytes under a family of its own, painted with those features on
  (`vert`, the vertical forms a vertical line's upright glyphs take). A
  host registers it like any face, with the features as the face's
  `font-feature-settings` descriptor, or turns them on for every run it
  paints in that family.

Wire changes landed with the scrolled reading mode (reader protocol
version 8):

- Artifacts and publications stamp protocol version 8; a decoder pinned
  to 7 must move with it.
- The layout record's `spread mode` has a third tag, 2 scrolled: each
  chapter is one continuous strip read through windows the size of the
  viewport, every window its own spread. A book whose spine's
  `page-progression-direction` is `rtl` scrolls leftwards, others down; a
  chapter whose blocks run across the book's axis (horizontal text in a
  leftward book, vertical in a downward one) is paginated instead, each
  page one window. Window `k` of a strip covers the chapter's CSS block
  range `[k·L, (k+1)·L)` from its block start (`L` the viewport's height,
  or its width for a leftward strip; the last window ends at the
  chapter's extent) and the device pixels `[D(k), D(k+1))` along the axis,
  `D(k) = floor(k·L·ratio + 0.5)`, the last ending at
  `floor(extent·ratio + 0.5)`; a leftward strip starts at the right edge
  of its first window. `first page alone` and `spread gap` are ignored.
- The artifact record carries an optional `f64` target block offset
  after `book page count`: where the line its locator lands on starts in
  its scrolled window, in CSS pixels from the window's block start (its
  top, or its right edge for a leftward strip). Absent for a spread of
  pages, for a page shown as a window, and for a window whose locator
  names no line.
- The revision layout (`RITONVR1`, layout result) carries an optional
  `f64` extent after each chapter's `end page` (the chapter's margins and
  strip, scrolled revisions only) and, after `complete`, an optional `u8`
  scroll axis: 0 down, 1 left.
- A located page (`RITONVR1`, location result tag 0) carries an optional
  `f64` block offset after its locator match: in a scrolled revision,
  where the line the locator lands on starts in that page's window, as an
  artifact's target block offset.
- A scrolled session keeps up to 10 artifacts live (6 for pages).
- A caret (`RITOTIR1`) carries its geometry as `x, y, width, height`
  (`width` is new, before `height`): the segment across its line, as a
  rect with no extent along the line, so `width` is 0 on a horizontal
  line and `height` 0 down a vertical one. A `u8` writing mode follows
  the geometry option: 0 horizontal-tb, 1 vertical-rl, the mode of the
  caret's line. A host reads arrow keys on a vertical-rl line as the
  browser does, as the key a quarter turn from them on a horizontal line
  (down along the line, left to the next line), before mapping them to
  movements.
- Every rect and point of a vertical-rl page is in the page's drawn
  space, like a horizontal page's: its hits, outline, caret geometry,
  selection and range rects are columns where its lines are drawn, and a
  point is read back the same way. A scrolled window's records move with
  its pixels, by the device rows `D(k)` it is drawn from.

Wire changes landed when the display list lost its digest (reader
protocol version 7):

- Artifacts and publications stamp protocol version 7; a decoder pinned
  to 6 must move with it.
- The artifact's display-list record no longer carries the 32-byte
  SHA-256 digest after the command count: the display list bytes follow
  it directly.

Wire changes landed when hit entries became the engine's classified
targets (reader protocol version 6):

- Artifacts and publications stamp protocol version 6; a decoder pinned
  to 5 must move with it.
- A hit entry is: `u32` page index, rect, `u8` kind (0 text, 1 link,
  2 image, 3 footnote, 4 footnote whose definition is not indexed yet),
  text, optional href, optional source point, optional target locator
  (the locator record every request carries), optional destination
  label, optional image source, optional image alt, optional footnote
  key. The `footnote pending` bool that closed the record is gone: it is
  kind 4.
- The exact source range request (`RITOESQ1`) and the text interaction
  request (`RITOTIQ1`) each end with a `bool` every-page flag. Unset, an
  artifact answers for the pages it draws, as before: a point must lie
  on one of them, and rects and caret geometry on other pages are left
  out. Set, it answers for every page of its revision, each in the
  display-list space of the spread that draws that page, so one live
  artifact places a range that runs across spreads — what a host that
  keeps a selection or a highlight across page turns needs. A host that
  paints straight from the answer leaves the flag unset.

Wire changes landed when revisions became complete on creation (reader
protocol version 5):

- Artifacts and publications stamp protocol version 5; a decoder pinned
  to 4 must move with it.
- The artifact record no longer carries the `terminal extent` bool after
  `height`: the `book page index` and `book page count` options follow
  the height directly, and both are present on every artifact of a
  whole-book revision (a revision holds its complete page table from the
  moment it exists).
- `adjacent availability` has three tags: 0 available, 1 chapter
  boundary, 2 terminal. The former `pending` (1) and `blocked` (4) tags
  described spreads a revision had not laid out yet; no revision is ever
  in that state.
- The search response (`RITOSRS1`) no longer carries the `scope complete`
  bool after `searched page count`; the count is the page table of the
  revision behind the artifact.
- A `complete` background advance carries no artifact: the first
  publication candidate already numbers its page against the book total.

Wire changes landed with the paint-geometry lowering (reader protocol
version 3, rito_flutter 0.3.0 era):

- The artifact request's layout record gained an f64 `render ratio` after
  the font-family override — device pixels per CSS pixel the host
  rasterizes at (its devicePixelRatio; 1 for a 1:1 canvas). Two bools
  follow it today: line-height force, then font-family force. Every raster snap in the
  display list lands on that grid. It is a paint parameter: pagination,
  page counts and revision identity are identical at every ratio, and
  an adjacent request inherits the session's current ratio. A ratio that
  is not finite and positive fails the request with
  `RITO_STATUS_INVALID_ARGUMENT`.
- Artifacts and publications stamp protocol version 3; a decoder pinned
  to 2 must move with it.
- Text and ruby runs (opcodes 12 and 13) carry glyph paint only — font,
  colour, text shadows — followed by line height, link target, source
  text and offset, then the cluster list: `u32` count and, per cluster,
  `u32` UTF-8 byte offset, `f64` x, `f64` y. The run's inline box and
  decoration line, its spacing, its `ruby-align`, the right-aligned
  marker flag and the vertical flag no longer exist on the wire: every
  glyph is placed by its origin, a column's rotated marks arrive as
  their own runs under a transform primitive.
- A ruby run's cluster origins are alphabetic baselines like a text
  run's (they were the annotation's em-box top): the engine places the
  annotation line over its base and a host draws every cluster the
  same way whichever run it belongs to.

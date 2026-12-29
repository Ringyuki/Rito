## 0.12.0 - 2026-12-29

### Books with faults a browser forgives open

- A linked stylesheet the book does not have is left out, an alternate
  stylesheet waits to be chosen, a spine item the manifest does not list is
  passed over, and CSS escapes (`"\@宋体"`) are read; each used to fail the
  book. So did an archive whose footer miscounts its entries.
- A chapter that is not well-formed XML is read the way an HTML parser reads
  it. One `<img alt>` used to leave the whole chapter blank.
- A locator whose anchor the chapter does not have goes to the chapter's
  start instead of failing.

### The application's own CSS

`RitoLayoutRequest.userStylesheet` is a stylesheet of the application's own,
cascaded as a browser cascades a user stylesheet: a declaration marked
`!important` outranks the book's, `style` attributes included, and any other
yields to it. A book is laid out as its CSS asks, so this is where an
application changes that: `p, p * { text-wrap-mode: wrap !important }` wraps
the paragraphs of a book that asked for `white-space: nowrap`, which otherwise
run off the page as they do in a browser.

### Highlights that take white space show

`exactSourceRange` answers with rects whatever white space a range takes. One
that ended where the next paragraph starts (a whole paragraph selected in a
book that writes each on lines of its own), began at the end of the one
before, or crossed an element with spaces of its own beside the text's was
`unavailable`, or `pending` for good, so a stored highlight never showed.

### Releasing pages of a closing session

`releaseArtifact` on a session that is closing does nothing: the session lets
go of its pages itself. It used to throw, and the controllers reported it as
an error each time a reader closed. `RitoScrollReaderController` hands its view
the new pages before it releases the ones they replace, and a page painted
once more after its release paints without images instead of throwing.

## 0.11.0 - 2026-11-21

### A stored position that names no chapter opens the book at its start

The locator a session opens with is treated as persisted data all the way
down: when its href names no chapter of the book (a position saved against
another edition, or written in a form the book does not use), the book
opens at its start instead of failing, and the first artifact's
`matchedBy` is the new `RitoLocatorMatch.bookStart`. A later
`requestArtifact` whose href names no chapter still fails, leaving the
reader on its page. Reader protocol 10.

### A finger's speed is measured from when it came down

A release's speed is measured as touch toolkits measure it: from when the
finger came down, over its last 100 ms, and none once it has held still
40 ms. A short drag held still before it lifts goes back instead of turning
the page as if flicked, and so does a nudge after the finger has rested on
the page. `RitoPageTurnDragRecognizer.onStart` gives when the finger took
hold (it came down, or went across from where it is followed), and
`RitoPageTurnController.dragStart`'s `at` is that time.

### When a turn begins, lands and ends is the engine's

`RitoPageTurnController` keeps its API and asks the engine (through the C
ABI, the same decisions as the web's) when a turn begins, lands and ends and
what a finger, a key or a jump does to one on screen; it carries out what the
engine asks. Where the two readers differed, they now do as follows:

- A pull against the first or last page moves it and is no turn: no
  `RitoPageTurnStarted` / `RitoPageTurnEnded`.
- A finger that cuts into a turn takes the page the moment the reader has
  landed that turn, where the picture is by then; one that lifts meanwhile
  still makes its turn.
- Every key pressed while turns land turns a page; a key toward no further
  page leaves the turn on screen alone; a key pressed while a turn waits for
  its page takes that turn's place, and so does a finger that comes down.

### Page turns move by the engine's motion

A page turn's motion — the finger while it holds the turn, the release that
decides it, the spring, a pull against the end of the book and a turn cut
into by another — is the engine's now, through the C ABI, the same as the
web's to the bit. `RitoPageTurnPhysics` keeps its numbers, which feed the
engine's rules, and its hooks: `resist`, `lands`, `begins` and `settle` now
answer null to leave a decision to the engine (the base class does), so
physics of your own replace only what they answer. A turn that arrived but
could not land still goes back from its neighbour.

`RitoPaperTurnEffect(motion:)` takes `RitoPaperTurnMotion`, the numbers the
paper moves by in place of the engine's defaults.

### Physics given to the controller outrank an effect's

`RitoPageTurnController(physics:)` is now optional, and physics passed to it
move turns whatever effect is shown, as the web's `physics` option outranks
an effect's; without them a turn moves by the physics its effect brings,
else by the built-in rules. `physics` reads null when none were given, and
the new `effectivePhysics` says which move turns now. The README shows an
effect and physics of your own.

## 0.10.0 - 2026-11-05

### Vertical text set as Chromium sets it

A vertical-rl chapter's boxes take their margins, padding and borders on the
sides its flow puts them; each line hangs from its central baseline; each
upright glyph stands in its face's vertical forms at the font's vertical
origin and advances by its vertical advance (by the face's whole-pixel
height when the face has no vertical metrics), and Latin and digits in a
mixed line lie turned a quarter; ruby
annotations stand on their base where Chromium places them; an image
sizes to the column's length; and `text-combine-upright: all` text sets as
one horizontal string within an em of the column, in narrower forms or
scaled when it is wider than 1.1em; an inline box in another writing mode
lays out as an inline-block across the line; and a block's minimum and
maximum block size bound it. The artifact protocol is version 9:
`RitoFontRef.features` lists the OpenType features (`RitoFontFeature`) a
reference turns on. A reference with features is the same bytes as a face
under a family of its own (`vert`, the vertical forms; `hwid`, `twid`,
`qwid`, a combined string's narrower forms); the font cache
registers it like any face and the painter draws every run in that family
with those features on.

### Emphasis marks

`text-emphasis` (its longhands and their `-webkit-` and `-epub-`
spellings) paints as Chromium paints it: each character that takes a mark
gets one at half its size outside its em box, over or under the line (a
vertical line's right or left), and the marks move the lines around them
as Chromium's do. Marks arrive as annotation runs; nothing changes in the
protocol.

### Scrolled reading

A session asked for `RitoSpreadMode.scrolled` lays each chapter out as one
continuous strip read through windows the size of the viewport, one window
a spread, down the screen, or leftwards for a book whose pages progress
right to left (a chapter whose text runs across the book's axis is
paginated, each page one window). The revision layout says which way
(`scrollAxis`) and how long each chapter runs (`extent`), an artifact says
where its locator's line starts in its window (`targetBlockOffset`), and a
located page says the same (`blockOffset`). `RitoScrollReaderView` over a
`RitoScrollReaderController` shows the windows end to end in a scrollable
on the device grid, moved by any `ScrollPhysics`, keeps the windows near
the reading line loaded, makes the window under it the visible page, says
where the reader reads at rest (`position`) and what a tap is on
(`onTap`). `RitoScrollWindows` places the windows by the rule the engine
paints them by, each with the page it shows. An app selects with its own
gestures: `RitoScrollReaderViewState.pointAt` (through a `GlobalKey` on the
view) gives the window, page and display-list point under a view point, a
text interaction asked with `everyPage` answers across windows with each
window's rects in its own display list, and `windowOverlay` draws what the
app highlights over each window, moved with it.

### Vertical pages are read where their columns are drawn

A vertical-rl page's hits, outline, selection and range rects and carets
are in the page's drawn space, as a horizontal page's are: columns where
its lines are drawn, a point read back the same way, in a scrolled window
too. `RitoCaretGeometry.width` is new: a caret is the segment across its
line, `width` 0 on a horizontal line and `height` 0 down a vertical one.
`RitoCaret.writingMode` (`RitoWritingMode`) is the mode of the caret's
line; on `verticalRl` read an arrow key as the key a quarter turn from it
(down along the line, left to the next line), as a browser does.

### Request IDs taken before the call

`RitoReaderSession.takeRequestId()` holds the next request ID for the
caller, so calls issued back to back never share one; the page source takes
its IDs that way.

### Line edges are decided as each line is broken

A paragraph decides its line-end trims, the punctuation pairs a break
separates and its split ruby bases one line at a time, building itself at
most twice however many lines decide (once per decision before). A pair
trim that an earlier decision suppressed and a later one moved off its
break is applied again, as Chromium applies it: some CJK dialogue lines
now hold the character Chromium puts on them.

### Line breaking fixes

A `<br>` breaks the line under `line-break: anywhere` and after a preserved
space (both were laid out as one line). A paragraph shaped as a single run
longer than 64 KiB, as a volume written as one block in one font can be,
lays out instead of failing. A ligature is measured by its own glyphs in
every run, not only the paragraph's first. A line that gives the start of an
item to the next line (a ruby base that does not fit) keeps an
inline image that comes before that item, as Chromium does. An ideographic
space (or another space separator) that overflows a line hangs past its end
where the line may break after it, instead of sending the text before it to
the next line. A short ruby (a base of at most four glyphs under an
annotation of at most eight) moves to the next line whole instead of
breaking inside its base, as Chromium keeps it.

### Lines break as Chromium breaks them in every language

Each text item reads the ICU line rules its content language (`lang`) and
`line-break` value select, as Chromium's ICU does: Chinese text, and
Japanese and Korean text under `line-break: normal` or `loose`, reads the
curly double quotes as brackets and may start a line with 〜 or ゠;
`loose` also breaks before iteration marks and centered punctuation and
between inseparables; a quotation mark breaks only between East Asian
characters; a number keeps its prefix and postfix together only as a
number does. `word-break: break-all` and `keep-all` add and withhold
breaks per text item as Blink does, and `line-break: anywhere` applies
only to its own text. A line broken before spaces ends after them, and a
no-break space never hangs past the line's end. `-webkit-line-break` and
`-epub-word-break` (and `-epub-text-transform` and `-epub-caption-side`)
reach the engine as the properties Chromium aliases them to.

### Images and inline-blocks aligned middle

An image or inline-block styled `vertical-align: middle` centres on its
line as Chromium places it: its box moves by half its ascent less its
descent, less half its parent's x-height, so its middle sits half the
parent's x-height above the parent's baseline, down a vertical line too.
calibre's centred plate pages, a page-wide spacer and a full-height block
both aligned middle, now stand where Chromium draws them.

### An inline box after a forced break measures on the next line

An inline-block right after a forced break starts the next line when a box
measures its content's widest line, as Chromium measures it: a
shrink-to-fit table column holding `text<br><inline-block>` takes the wider
of the two lines instead of their sum, and an inline box opening there
brings its padding along.

### Block sizes sit on the layout grid

A box's fixed, minimum and maximum block size sits on the LayoutUnit grid,
truncated as Chromium stores a used size: paragraphs held to
`min-width: 1.6em` down a vertical page stack 25.59375px apart instead of
25.6, so their excess no longer piles up over a page and moves where the
next page's lines start.

### Images down a column snap like any inline image

An image in a vertical line paints placed by its `object-fit` and snapped
to whole CSS pixels, as an image in a horizontal line does: a plate
centred down a column no longer lands a pixel off.

### A block past the page end opens the next page

A block whose start lands past the end of the page, after a line or plate
taller than the page, opens the next page however small it is, as
Chromium breaks before it: a page-break `<div>` after an over-wide plate
no longer hangs off the bottom of the plate's page.

### Inline-blocks lay out as atomic inlines

An element styled `display: inline-block` lays out as Chromium's atomic
inline whatever its tag: it takes its own `width` and `height` (a
percentage across a vertical line resolving against the page when the
line's own size is open, as Chromium's orthogonal fallback does), an empty
one still stands on its line at its size, and one holding blocks lays them
out inside it. calibre's centred-plate pages now land on the page Chromium
shows them on, with the plate centred across it.

### Margins through nested wrappers collapse as one set

Margins collapsing through several plain wrappers join as one set, the
largest positive plus the most negative, as CSS collapses adjoining
margins: a negative margin deep in a chain of wrappers no longer cancels
against only the nearest one, which left a title page's heading lower
than in the browser.

### A missing image without alt keeps the icon

A missing image with no `alt` attribute lays out as Chromium's 16px
broken-image icon, as one with alt text does; only an empty `alt`
collapses. A missing image in a short line no longer leaves every line
after it a pixel high.

### A clearing block keeps its margin inside

A block with content that clears the floats before it keeps its top margin
inside its container, as Chromium settles the container's position above a
block cleared past adjoining floats: floats opening a box no longer move
down by the margin of the paragraph that clears them.

### A box that breaks across pages is sliced

A box that breaks across pages paints as Chromium slices it: the fragment
that breaks before or inside a child (or between a paragraph's lines)
keeps the rest of the page, and no fragment strokes a border on an edge
the break cut. A bordered box whose illustration moves to the next page
draws its side borders down to the page bottom above it, with no bottom
border there and no top border where it resumes. Box fragments say which
block edges a break cut (`BlockCuts`).

### A letterboxed image snaps where it is placed

An image letterboxed by `object-fit: contain` is placed in its unsnapped box
and the placed rect then snaps to whole pixels, as Chromium snaps it: a thin
rule image scaled into a fractional box rasters on the one row the browser
draws it on instead of smearing across two. A raster placed under a pixel
tall or wide keeps one pixel where its start rounds, as the browser keeps
it, instead of arriving as an empty image the image cache rejects; only one
thinner than four LayoutUnits paints nothing.

### A ligature paints as one cluster

A ligature paints as one cluster from its start, and the cluster after it
joins when the whole ligature steps by its glyph's advance, so a pen
drawing clusters (the GPU pen) and a pen drawing strings both draw the
ligature the font forms: an embedded face's contextual pair of em dashes no
longer paints as two isolated dashes a pixel above the browser's joined
bar. Text fragments keep a cluster per character, which now says whether it
continues a ligature (`ClusterPosition::continues_ligature`), so selection
still reaches inside it.

### Vertical text draws its decoration lines

An underlined or overlined run in a vertical line (a link in a vertical
table of contents) draws its line down beside the column, where Chromium
draws it: Japanese and Korean text swaps the two lines, its underline on
the right and its overline on the left, where other text draws its
underline, a pixel off the em box. The display list gains a decoration line
command, lowered to a filled rect; the artifact protocol is unchanged.

### Justified items end on the grid by their exact advance

On a justified line, each inline item (a ruby pair, a styled span, the text
between them) ends at the 1/64px ceiling of its exact advance, its glyphs'
fixed-point advances plus its justification shares, as Chromium snaps an
item's width; a share that lifts an item only slightly past a grid point
no longer leaves it on the point below.

### An illustration lends only the space under it to the ruby after it

A ruby line after a line holding only an image (an illustration paragraph)
reaches only into the space under the image, as Chromium measures that
line's content by the image, instead of half the image line's height.

### Vertical ruby text moves with its ruby box

In a vertical line, the text of a ruby element moves by the rounding of
the element's start down the line to a whole CSS pixel, every base of one
`<ruby>` with the first, as Chromium paints a box's text; plain text keeps
its fractional place, and ruby bases no longer sit a pixel off the
browser's.

### Ruby bases align to a justified line's edges

In a justified paragraph, a ruby whose annotation is wider than its base
sets its base against the line's start when it opens a line, and against
the line's end when it ends a justified line, with the annotation's spare
width on the other side, as Chromium aligns ruby at line edges; elsewhere
the base stays centered under its annotation.

### Every bracket and quote trims as Chromium trims it

Adjacent CJK punctuation trims by Chromium's classes for every bracket,
not only a fixed list: the CJK double prime quotes (`〝〞〟`) and any other
fullwidth bracket trim like `「」`, a fullwidth opener after a narrow one
(`(「`) and a fullwidth closer before a narrow one (`」)`) trim, the middle
dots `·` and `‧` make their neighbours trim as `・` does, and each of these
closers can trim at a line end.

### A chapter takes only the stylesheets it links

A chapter lays out under the stylesheets it links and embeds and no
others, as a browser applies them: a chapter without a `<link>` no longer
takes every stylesheet the package lists.

### An inline table moves to the next page whole

An inline table (`display: inline-table`) moves to the next page whole
when it does not fit what is left of the page, as Chromium fragments an
atomic inline, instead of breaking between its rows like a block table.

### A line's last glyph is measured unkerned

A line's last glyph is measured as Chromium reshapes a line's end: where
the shaper marks the break after it unsafe (a kern pair with the space
that hangs after it, or with the next line's first character), the glyph
takes the advance it shapes to alone. A line that fits only with that
kerning breaks before the glyph, and a justified line spreads the slack
its unkerned end leaves, in Latin text as in CJK.

### A no-break space justifies as a space

A justified line spreads the gap after a no-break space with the other
word gaps, as Chromium treats the no-break space as a space when it
justifies, and a no-break space ending a justified line counts as content
instead of hanging.

### Inline blocks stand on their margin box

An inline block stands on its line by its margin box, as Chromium lays it
out: its margins, borders and padding surround its content, take their
room along the line and push its last line's baseline down, so the line it
rides grows by them.

### Closers are trimmed across element boundaries

A closing bracket or quote that overflows a line by half its width is
trimmed to keep it on the line when the line crosses an element boundary
and when the closer ends its element, as Chromium does since version 153.
Such a line no longer sends a whole note, or the run after an annotated
name, down to the next line, and a trimmed closer keeps the end padding of
the box it closes.

### Inline box edges break as Chromium breaks them

An inline element's start and end margin, border and padding take their
width as Chromium's open and close tags do. A line that breaks where the
element opens sends that start to the next line with the element's
content, instead of leaving it on the line above or pushing the character
before it down. Nested elements each add their own, an empty element takes
its width, vertical text reads the top and bottom sides, and percentage
padding resolves against the containing block.

### Ruby reaches into the space above its line

A paragraph's first-line ruby reaches into the space above the line before
the line grows, as Chromium lays it out: the collapsed margin above the
paragraph and the space under the previous paragraph's last line, not
across a top border or out of a paragraph that is its own formatting
context. A ruby line that opens a page takes its whole height there.

### Ruby overhangs only on its own line

A ruby whose annotation is wider than its base overhangs the text before it
only when that text is on its own line, as Chromium lays it out: a ruby
opening a line starts its annotation at the line's start. A justified,
centered or right-aligned line that ends where the next element's first
character did not fit aligns as Chromium aligns it, counting each ruby on it
at its full width, so such a line ending at a ruby is not stretched.

### Word selection steps past spaces

Extending a selection by a word moves to the end of the next word or the
start of the previous one past spaces and punctuation, as the browser does;
it stopped right after the space.

### A long `<br>`-broken paragraph lays out as fast on a phone as on a desktop

A chapter written as one block of `<br>`-separated lines no longer has its
text shaped again for every wrapped line that ends in a closing bracket or
quote before a `<br>`, which made such a chapter several times slower to lay
out at a phone's width; what is laid out is unchanged.

## 0.9.0 - 2026-10-20

**Breaking:** requires Flutter 3.47, whose Flutter GPU samples a page image's
own texture.

### A finger turns the page as the web reader takes it

`RitoPageTurnView` takes a drag as the web reader does
(`RitoPageTurnDragRecognizer`): by the first finger down, a touch or a
stylus — a mouse no longer turns pages — once it has moved 5 logical px
either way, from where it came down, every sample at its event's time. A
finger sliding up or down the page (across the way its physics turn pages)
does not turn it, however it drifts; it is followed from where it is, and
turns the page from where it goes the way pages turn. A
turn let go goes on as fast as the web measures the finger: from the turn's
last five samples, the later ones weighing more, instead of the platform's
velocity tracker on the raw finger; a finger taken away, or one whose turn
another cuts into, leaves the turn going at that speed. While a turn is
open the controller steps every frame, held or not, its first step a frame
long. A finger that comes down while a turn lands takes the page by where
it came down; one dragging when the reader jumps or lays out again is let
go. A turn whose page is not in its slot yet, by a finger or a key, waits
for it and then begins, a finger's page where the finger is by then,
instead of beginning at once and fading the page in. **Breaking:** `dragStart` and `dragUpdate` take the sample's time as
`at`, and `dragEnd` takes where and when the finger lifted instead of a
velocity; a host feeding the controller from its own recognizers passes
its pointer events' `timeStamp`s (left out, the controller's clock tells).

### Flat turns drawn as the web draws them

`slide`, `cover` and `fade` draw a page from the device pixel the web puts
it on (its offset rounded as `Math.round` does) texel for texel, where they
filtered it at a fraction of a pixel, and the cover's edge shadow as the
web's: its alpha at the edge a byte, its strength from the page as drawn, a
column of device pixels at a time. Against the web's own frames, at three
pixel ratios, every pixel is the same but where a blend lands on an exact
half.

### The web's paper turn

`RitoPaperTurnEffect` turns a page as the web reader's paper turn does: the
page curled over on itself under the finger, its back showing its own print
through, lit from over the reader's shoulder with its shadow on the page
beneath. Its motion and geometry are the engine's, the same frames giving
the same bits as on the web; it is drawn with the web's shaders on Flutter
GPU, which the app enables, and as `cover` where that is not to be had. A
page is read from its mipmaps, made on the GPU, linearly between them and up
to eight times along a squeeze, as the web reads it; where the backend
cannot render into a texture's smaller levels (OpenGL ES), over each pixel's
footprint on it instead. It samples the textures the page images were drawn
into, not a pixel copied; a turn waits the moment a page image just made
takes to be drawn, as it waits for a page being laid out, and then begins
where the finger is. An effect may now bring its own `physics`, which the
controller takes over its own, be `warm`ed between turns once the pages
beside the one shown are painted, and say through `canDraw` that it cannot
draw a turn yet; `RitoPageTurnPhysics.travelAcross` gives physics the width
a turn crosses. `RitoPaperTurnEffect(now:)` takes the clock the leaf moves
by, in ms, as the web's `createPaperTurn({ now })` does. **Breaking:** an
effect that implements `RitoPageTurnEffect` rather than extending it adds
`physics`, `warm` and `canDraw`; `RitoPageTurnController.physics` is the
physics the controller was given, no longer those its effect brings.

## 0.8.0 - 2026-10-19

### Ranges across ruby resolve

A selection or annotation that runs over a ruby base resolves and is drawn
instead of failing as source-unavailable: the source's annotation text is
not on the line, so it is no longer required there. A caret or range inside
a ruby base lands on the base's own text node, and a search match across
elements (a ruby base, a word in `<em>`) anchors the whole match instead of
its longest stretch inside one element.

### The first page is drawn before the book is paginated behind it

`RitoReaderController` starts paginating the book once the first frame has
drawn the page it opened on, and every background step readies at most
its budget of chapters (a chapter for each page) before pagination begins
instead of parsing and styling the whole book in one step, so a step never
holds the isolate for the whole publication.

### A page's records are read when a host needs them

`RitoPage` carries a page's index and size only. What the page holds — its
hits, semantic outline, text and text runs — is a `RitoPageRecords` read
with `RitoReaderSession.readPage(prepared, pageIndex)` when a host first
needs it, as a browser hit-tests what it painted when a pointer arrives;
the engine no longer builds them, nor the host decodes them, for every
artifact it draws. `RitoHitResolver` takes the records of the pages a tap
may land on: `RitoHitResolver([await session.readPage(prepared, index)])`
replaces `RitoHitResolver.forArtifact(artifact)`. The native ABI gains
`rito_read_page`.

### A line holds a text run per inline item

A line's text in one inline item is one text paint command and one text
page target, as the browser keeps one text fragment per inline item on a
line: the words, justification points and re-anchored ideographs it was
placed in stay inside it as the origins its clusters step from, so every
pixel is the same. A caret, a selection edge or a hit inside a run lands on
the cluster edges the run is drawn with instead of a proportional share of
its width, and a double tap selects the word the browser selects.

### A run's clusters are views of one table

`RitoTextPaintCommand.clusters` is a `RitoClusters`: the run's cluster
bytes, origins (x and y interleaved) and joins flags as `Uint32List`,
`Float32List` and `Uint8List` views of a table every run of the display
list shares, read where the message holds it. `RitoClusterPosition` is
gone; read cluster `i` as `bytes[i]`, `origins[2 * i]`, `origins[2 * i + 1]`
and `joins[i] == 1`. Runs that paint alike share one `RitoRunPaint`. The
text paint commands' constructors are no longer `const`.

### The engine runs on the calling isolate

`RitoNativeGateway` (formerly `RitoIsolateGateway`, still available as a
deprecated alias) calls the engine on the isolate that holds it instead of
a worker isolate: an answer is ready within the task that asked for it, so
the frame that asks for a layout can draw it, and no bytes are copied into
transfer buffers on the way. The reader controller lays the whole book out
four pages at a time, each step after the isolate's other work, instead of
512 pages a step. Opening a book and the first search hold the isolate
while they run. A host that asks for a relayout before a frame builds
(from `didChangeMetrics`) has the new page drawn in that frame. `RitoNativeWorkerTerminatedException` is deprecated:
nothing raises it.

### A range between two carets comes back with them

A text interaction that resolves the range between two caret addresses
answers with both carets, geometry and source point included, as a range
resolved from points does: a host that kept only the addresses of a
selection holds its ends as resolved.

### Clusters a pen reaches from the one before join its string

`RitoClusterPosition.joins` marks a cluster the one before it reaches by
its bare glyph advance, and the pen draws it inside the string started
before it: the text from each cluster that does not join up to the next
one is one paragraph, so a page of Latin text lays out a few hundred
paragraphs instead of one per character. Cluster origins arrive at
float32, the precision the canvas takes them at; the display list is
`RITODL1` format 3.

### Decoding an artifact allocates no view per number

The wire reader reads every number through one view of the message's
bytes; it made a view and a slice for each, which for a page of text cost
as much as laying the page out.

### A resize lays out only the spread it shows

A request at a new size lays the chapter out only through the spread the
reader stays on and the page after it, instead of the whole chapter. The
rest is laid out when a turn reaches it, or when a search, a text
interaction or a page table reads it; every spread is the one laying out
the whole chapter shows.

### Protocol and breaking changes

The artifact protocol is version 7 (was 6): the display list record no
longer carries a SHA-256 of its bytes. No host read it, and the engine
hashed the display list of every artifact it published, as for every
size of a window being resized. `RitoDisplayListPayload.semanticDigest`
is removed.

`RITONVQ1`'s layout query ends with a `whole` flag and `RITONVR1`'s page
table with `complete`. `RitoReaderSession.revisionLayout` takes `whole`
(default `true`, which is what it did until now): without it the table
holds the pages laid out so far, which `RitoRevisionLayout.complete`
reports. Locating a position no longer lays out the rest of its chapter.

`RitoReaderSession.advanceBackground` takes `maxPagesPerQuantum` (was
`maxTopLevelNodesPerQuantum`, which no layout read): a step lays the
publication out by at most that many pages, and its candidate comes with
the step that lays the last page out. `RitoReaderController.paginationQuantum`
counts pages too; its default of 512 lays most books out in one step.

## 0.7.0 - 2026-10-17

### Ranges across paragraphs inside one wrapper resolve

A source range spanning paragraphs that a chapter wraps in one element
(a `<div>` around the text) resolved as unavailable: the paragraphs
shared their wrapper's block, so their text ran together and no longer
matched the source. Each paragraph now counts as its own, so such a
highlight gets its rects, and a selection across paragraphs copies with
the blank line between them.

### A relayout no longer waits behind the whole-book pagination

`RitoReaderController` started paginating the whole book again right
after every `relayout`, and a pagination step holds the session for as
long as the book takes, so a relayout requested meanwhile (the next size
of a window being resized) waited for it. Pagination now waits until no
relayout has been asked for `RitoReaderController.layoutSettle` (300 ms).

### A page lays out only the characters no page has painted yet

The page painter lays each character of a run out as its own paragraph
and meant to keep them across paints, but kept them on a target it made
anew for every paint: every page, and a page painted again (a turn
settling, a neighbour's texture), laid out every distinct character it
showed. One cache now serves every page and session, keyed by the
character, its font family stack, size, weight and slope and its ink; it
keeps at most 2048 (some twelve megabytes), dropping the least recently
used first. Measured under
flutter_tester on 450-character pages of a CJK book: a new page from
about 10 ms to 2 ms, a page painted again from 10 ms to under 1 ms.

### Box shadows paint as Chromium paints them

A box whose corners are rounded differently cast a square-cornered shadow
that showed past its rounded corners; the shadow now takes each corner's
radius. A spread shadow on a square box stays square, a corner smaller
than the spread grows by the CSS corner correction, and the shadow is cut
out along the box's rounded outline, one pixel inside an opaque
background, so no thin grey line shows along its edges. Only the blurred
shadow paints: the shape it is cast from was also drawn, unblurred, as a
hard ring around any box with a spread.

### Floated images, `::before` and `::after`, and `position: absolute`

The engine lays out three more pieces of CSS that chat-style pages
(avatars beside speech bubbles with pointed tails) are built from. A
floated image that opens its block's content floats, with the following
lines and floats beside it; it used to stay an inline image on a line of
its own. `::before` and `::after` are generated, as text, a block, a
float or an absolutely positioned box by their `display`, `float` and
`position`, showing their strings and `attr()` values (`counter()`,
quotes and images show nothing). `position: absolute` takes a
block-level box out of the flow and places it against its nearest
positioned ancestor by its insets.

### No blank page before an illustration that follows an empty element

An illustration sized to the page left a blank page before it when it
followed an element with no height, such as a `<div>` holding only an
anchor: the empty element took no space but counted as content, so the
illustration's line, a few pixels taller than the page, broke to the
next page instead of overflowing on this one as it does in a browser. An
element with no height now leaves the page empty, as in Chromium; its
margins still take space, and a forced break after it still starts a new
page.

## 0.6.0 - 2026-10-16

### Page turns tell an effect which page is which, as on the web

`RitoPageTurnPages.spread(slot)` says which spread of the book a slot
shows, like `TransitionPage.spread` in `@ritojs/kit`: what tells a page
from every other from one turn to the next, in reading order. The next
page's is one more than the current page's and the previous page's one
less; a page keeps it as turns move it between slots, and when background
pagination renumbers it; a jump or a relayout numbers its page apart from
every page before it. It is counted by the turn controller, not taken from
the engine's page indexes, which start again at each chapter until the
whole book is laid out. **Breaking** for a class that implements
`RitoPageTurnPages`: it adds `spread`.

`RitoPageTurnTouch.farthest`, like `TransitionTouch.farthest`, is where
the finger was when it had carried the turn farthest the way the turn
goes; a finger short of it has come back. Frames and the release a
`RitoPageTurnPhysics` judges both carry it; a touch built without it is
at its farthest.

### Prewarming rasterizes the pages a turn starts from

`RitoPageTurnController(prewarm: true)` laid out both neighbours ahead
but rasterized no page until a turn's first frame drew it, which then
drew the page on screen and the incoming one. Now, once nothing moves,
it rasterizes the page on screen and both neighbours, one per task of the
event loop between frames, and does again when one changes at rest (an
image landing late, `invalidatePages`, a new pixel ratio): a turn starts
with nothing to draw. Three page images stay in memory at rest, as the
web reader keeps three. A controller disposed before that work is done
cancels it.

## 0.5.0 - 2026-10-14

### Unsupported sizing keywords no longer fail a chapter

A block or image sized with `fit-content`, `min-content`, `max-content`,
`fit-content()`, `-webkit-fill-available` or `stretch` used to fail its
chapter's layout. Until these sizes are computed they lay out as `auto`
(an image keeps its natural size), an intrinsic `max-width` caps nothing,
and the rest of the element's style — numeric widths and caps, padding,
margins and borders — still applies. A float with `stretch` or
`-webkit-fill-available` fills the available width; with the other
keywords it shrinks to fit.

### A peek leaves a pending navigation adoptable

`RitoReaderSession.peek` and `peekSpread` consume a request id without
being a navigation. One made between `requestArtifact` or `turn` and the adoption
of its result used to make that adoption fail as stale; the engine now
compares a candidate only against foreground requests, as the peek's
contract already said.

### A revision's page table, and any spread of it

`RitoReaderSession.revisionLayout` answers the page table of the revision
behind a page (`RitoRevisionLayout`): its spreads (`RitoSpreadPages`), the
pages of each chapter it lays out (`RitoChapterPages`) and where its TOC
entries land (`RitoTocTargetPage`). A page shown from a fresh request is
laid out with its chapter alone, so the table covers that chapter and
counts pages from zero; once the whole book is adopted it covers the
book. `peekSpread` publishes any spread the table lists as a prepared
read-only artifact at the cost of a peeked turn, and `commitSpread` makes
it the visible page with a compare-and-swap, so a jump to a known page no
longer goes through a locator and a layout request.

### Hit entries say what they are

Each `RitoHitEntry` carries the engine's classification — `RitoHitKind`
`text`, `link`, `image`, `footnote` or `footnotePending` — and, for a
link, where it leads (`targetLocator`) and what its destination is called
(`destinationLabel`). `RitoHitResolver` decides a tap by the kind and no
longer infers it from the fields an entry happens to carry, so a tap
resolves the way it does in the web reader.

### Geometry on every page of a range

`textInteraction` and `exactSourceRange` take `everyPage`: rects and caret
geometry then reach every page of the revision the range covers, each in
the display-list space of the spread that draws its page, so a host can
hold a selection or a highlight across spreads from one artifact. Without
it an answer covers the pages the artifact draws, as before.

### Faces the host cannot load

`RitoReaderSession.markFontFamiliesUnavailable` tells the engine of
publication faces the platform refused to load, by the family an artifact
lists them under. The next request lays out without them, so a run is
never measured with one face and painted with another.

### Overrides that yield to the publication

`RitoLayoutRequest.lineHeightForce` and `fontFamilyForce` say whether the
line-height and font-family overrides outrank the publication's own
declarations. Both default to `true`, which is what the overrides did
until now.

### Protocol and breaking changes

The artifact protocol is version 6 (was 5): a hit entry gains its kind,
target locator and destination label. `RITOTIQ1` and `RITOESQ1` end with
the every-page flag, `RITONVQ1`/`RITONVR1` gain the layout query and its
page table, the layout request gains the two force flags, and `RITOSPQ1`
asks for a spread by its position. The C ABI gains `rito_peek_spread` and
`rito_mark_font_family_unavailable`. `RitoReaderGateway` gains
`peekSpread`, which a custom gateway must implement
(`markFontFamiliesUnavailable` is on the optional `RitoFontGateway`), and
`RitoHitEntry.kind` is required of code that builds hit entries itself.

### Faster layout changes

The engine parses a publication's stylesheets once per worker instead of
once per chapter per layout, and its layout cache evicts in logarithmic time
(a full cache used to scan every entry on each insert, which made layouts
after the first slower than the first).

### Page turns and a reader controller

`RitoReaderController` owns the page a session shows: turns, jumps and
relayouts replace it and release the page they replaced, neighbours are
peeked once per page and released with it, background pagination adopts
the renumbered page by itself, and all session work runs one operation at
a time. `RitoPageTurnController` turns pages over it with the web
reader's physics and lifecycle (one start and exactly one end per turn,
with an outcome), committing on the reader while the animation plays,
prewarming neighbours and redrawing a page whose images land late.
`RitoPageTurnView` paints the turn with `RitoPageTurnEffects.slide`,
`cover`, `fade` or `none`, a layered effect, or an effect that paints the
frame itself from the page images. How a turn moves and looks is the
application's to replace: a frame tells an effect what is moving the turn
(`phase`), how fast, and where the finger took hold and where it is
(`touch`); an effect on a clock of its own asks for repaints (`repaint`);
and a `RitoPageTurnPhysics` subclass decides how far a finger carries the
turn (`travel`), how the ends of the book resist (`resist`), whether a
release turns the page (`lands`) and the `Simulation` that carries the
turn to rest (`settle`), which also decides when the turn is over. The
controller's drag methods take the finger's position and its velocity as
an `Offset`. A turn or a finger that arrives while a turn is on screen
cuts into it: that turn ends once the reader has landed it, wherever its
picture is, and the next begins where the page is and as fast as it moves
(`RitoPageTurnPhysics.begins` says otherwise; a release is judged by how
far the finger carried the turn, `RitoPageTurnRelease.from` being where it
took it; `RitoPageTurnController.isMoving` is true while a turn or what is
left of one is on screen).

### Pages never wait for their images

`RitoArtifactImageCache.prepare` returns its lease at once and each image
joins it as it lands, so a page turn presents immediately. The lease is a
`Listenable` and `RitoPageSurface` repaints from it: an image under a
second on its way paints nothing, then its loading placeholder (a block
tinted toward the text colour with a picture icon); a late image fades in
over it in 150ms; a failed one paints a broken-picture placeholder. A
read that failed because the host could not load the image's shard
(`RitoTransientResourceFailure`) is read again after 2s, 5s and then every
15s while a page shows the artifact, and at once when one shows it again.
`RitoPreparedArtifact.imagesSettled` completes once every image has landed
or failed, for a host capturing a finished page.

### Publications delivered as shards

`RitoReaderSession.openShards` opens a book split by `rito-pack` from its
skeleton shard. The skeleton carries every chapter, stylesheet and font
and every image's size, so opening, seeks, turns, peeks and whole-book
pagination behave exactly as on a session opened from the whole EPUB.
Each image sits in a shard of its own: the engine names it the first time
the image is read, and the gateway loads it through the `loadShards`
callback, hands it to the native session and retries the read. While the
native worker is idle, the gateway supplies image shards ahead of need,
nearest the chapter being read first, one at a time. Encrypted shards carry their own 32-byte keys.
`ritoNativeStatusResourcePending` reports a call whose shards could not be
supplied, with the shard ids in `RitoNativeException.pendingShards`; the C
ABI gains `rito_open_shards_with_pinned_fonts`, `rito_supply_shard`,
`rito_content_shards_near` and
`RITO_STATUS_RESOURCE_PENDING`, whose `error_out` carries a `RITOPSH1`
message.

### Line heights match the web reader

The engine now derives `line-height: normal` geometry — plain lines,
ruby annotations and super/subscript lines — from the fonts it shapes
with, the way Chromium does. A browser host used to measure these with
the DOM while a native host fell back to shaped metrics, so the same
book could paginate differently; both now get identical lines.

### Selection runs through the engine, exactly as on the web

`RitoReaderSession.textInteraction` answers the five queries a browser
reader runs, with the same engine code: `RitoCaretQuery` (the caret at a
point), `RitoRangeQuery` (the range between two carets, as when a handle
is dropped), `RitoRangeToPointQuery` (a kept caret extended to a point,
as while a handle or a character-wise drag moves),
`RitoRangeFromPointsQuery` (the range two points span, widened to words
or paragraphs) and `RitoMovementQuery` (a caret step by character, word,
line, paragraph or chapter edge, keeping its column across vertical
steps when the returned preferred positions are passed back). Word
boundaries come from the engine's segmenter, so CJK text selects words
the way it does in a browser. Points and geometry are in the artifact's
display-list space, and a `RitoCaretAddress` names the revision behind
the artifact it came from.

### Annotation targets are built and located by the engine

`RitoReaderSession.createAnnotationTarget` builds the target for a
selection's source range and `resolveAnnotationTarget` locates a stored
one, trying the source range (checked against its quote), then the quote
with the best-matching context, then the stored offsets, then the
length-scaled position, and returning the target re-anchored where it
landed with the `RitoAnnotationLevel` that found it. A
`RitoAnnotationTarget` carries the engine's canonical JSON in `json` —
the bytes a browser host stores for the same range; persist it as it is
— and its decoded contents, so the adapter never parses JSON.

### Reading positions are the engine's answer

`RitoReaderSession.tocEntryAtPage` names the TOC entry (its `tocId`) a
page reads under — the last entry, in TOC order, whose target sits at or
before it, the rule the web reader's active entry follows — and
`tocEntryAtPosition` names the entry a source position reads under, on
the source alone, for a stored highlight's chapter. `locate` places a
stored locator in an artifact's revision (`RitoLocatedPage` with whether
the artifact draws it, `RitoNotLaidOut`, or `RitoLocationUnavailable`), and
`compareSourcePositions` orders two positions for a turn's direction. An
empty `<a id/>` marker, an image id or an id after the last text now
resolves where a browser scrolls to it instead of refusing the target.

### Protocol

The wire gains `RITOTIQ1`/`RITOTIR1`, `RITOANQ1`/`RITOANR1` and
`RITONVQ1`/`RITONVR1`, and the C ABI gains `rito_resolve_text_interaction`,
`rito_resolve_annotation` and `rito_resolve_navigation`.
`RitoReaderGateway` gains `textInteraction`, `annotation` and
`navigation`, so a custom gateway must implement all three.

## 0.4.0 - 2026-09-29

### A stored highlight is projected by the engine

`RitoReaderSession.exactSourceRange` asks where a durable source range
lands on the pages an artifact draws. Persist what a highlight _is_ —
the manifest href plus the source-tree node paths and UTF-16 offsets of
its endpoints — and pass it back; the answer is
`RitoExactSourceRangeResolution`, whose rects are in the artifact's
display-list space like `RitoHitEntry.bounds`.

This projection could not be rebuilt host-side. A run's mapping back to
its source node is piecewise: collapsed whitespace leaves gaps, and a
run split at a space shares its seam offset with the next run, which a
range start and a range end resolve differently. Hit entries carry no
source offsets at all. The call also checks the text it landed on
against the range's own source text, so an anchor whose text has since
changed reports `RitoExactSourceRangeStatus.unavailable` instead of
painting over unrelated words.

Rects cover only the pages this artifact draws. A range that resolved
elsewhere comes back resolved with no rects and `firstPageIndex` set:
navigate there and ask again. `textRangeGeometry` is unchanged and
remains the op for a range already held in page coordinates, such as a
live selection.

The wire gains `RITOESQ1` and `RITOESR1`, and the C ABI gains
`rito_resolve_exact_source_range`. The artifact protocol version is
unchanged.

### OpenHarmony builds compile rito-ffi for the OHOS targets

The Flutter-OH toolchain runs build hooks for a HarmonyOS build with a
Linux target and the OpenHarmony SDK's LLVM as the C compiler, so the
hook used to take it for a cross-architecture Linux desktop build and
refuse it. A C compiler under `openharmony/native/llvm/bin` now selects
`aarch64-unknown-linux-ohos`, `armv7-unknown-linux-ohos` or
`x86_64-unknown-linux-ohos` by architecture, links with that SDK's
`clang` against its `sysroot`, and ships `librito_ffi.so`. Other Linux
builds are unchanged.

Install the Rust target for the pinned toolchain, for example
`rustup target add aarch64-unknown-linux-ohos`. The HAP also has to
carry `NativeAssetsManifest.json`, which Flutter-OH bundles from the
release after `3.41.10-ohos-1.0.1`.

### Breaking

`RitoReaderGateway` gains `exactSourceRange`. A host that implements
that interface itself (a test double, usually) must add the member.

## 0.3.0 - 2026-09-14

Breaking, and larger than a point release: a frame is no longer a list of
paint commands, and the session no longer carries the bounded-work
surface. The artifact protocol is version 5 (was 3).

### A frame is a primitive list

`RitoDisplayList` and `RitoCommand` are replaced by `RitoPrimitiveList`
and `RitoPrimitive`. Every command type is gone with them —
`RitoPaintBlock`, `RitoPaintImage`, `RitoPaintPage`,
`RitoPaintHorizontalRule`, `RitoClipRect`, `RitoOpacity`,
`RitoTransform`, `RitoTranslate`, `RitoPushState`, `RitoPopState` — and
the fields that only they carried: `borderBox`, `boxSize`, `radius`.

The engine now resolves boxes, rules and page grounds itself and emits
what a canvas draws: `RitoPrimitiveFillRect`, `RitoPrimitiveFillPath`,
`RitoPrimitiveStrokePath`, `RitoPrimitiveDrawImage`,
`RitoPrimitiveText`, `RitoPrimitiveRuby`, `RitoPrimitiveShadow`,
`RitoPrimitiveClipPath`, `RitoPrimitiveOpacity`,
`RitoPrimitivePushState`, `RitoPrimitivePopState`,
`RitoPrimitiveTransform`, `RitoPrimitiveTranslate`. Paths arrive as
`RitoDevicePath` built from `RitoPathOp` values (`RitoPathMoveTo`,
`RitoPathLineTo`, `RitoPathRect`, `RitoPathArc`, `RitoPathEllipse`,
`RitoPathClose`) with `RitoFillRule`, `RitoStrokeCap` and
`RitoDashPattern`; a tiled background arrives as `RitoTilePlan`, a page
ground as `RitoFillGround`, and a transform as `RitoDeviceScale`,
`RitoDeviceRotate`, `RitoDeviceTranslate` or `RitoDeviceTransform`.

A host that walked commands and decided how to draw a block now walks
primitives and draws them. There is no layout decision left on the host
side, which is the point of the change.

### A text run carries cluster origins, not spacing

`RitoRunPaint` loses its letter- and word-spacing fields, `rubyAlign`
and `topAnchorAscentPx`. The engine folds spacing, justification and
annotation alignment into per-glyph-cluster origins, delivered as
`RitoClusterPosition` on the run's `clusters`. A pen draws each cluster
at the origin it is given and computes no placement of its own.

`renderRatio` is new on the layout: the device pixels per CSS pixel the
artifact was resolved at. `withLayout`, `withRenderRatio` and
`withRequestId` are new request helpers.

### The bounded-work surface is gone

- `RitoWorkBudget` is removed, with its `localPageCap`,
  `maxForegroundQuanta` and `maxTopLevelNodesPerQuantum` fields.
  `peek()` and `turn()` no longer take a `work:` argument — drop it at
  every call site. The session never read the budget: a target chapter
  is paginated whole in one native call.
- `RitoPendingExactSeekDriver` and `RitoPendingExactSeekLimitException`
  are removed with the exact-seek retry loop they drove, and
  `ritoNativeStatusExactSeekPendingV1` leaves the barrel. An exact open
  or seek returns either the artifact or a terminal error.
  `RitoResumableExactSeekGateway` stays: a seek issued while a
  superseded adjacent turn consumed native request ids still needs a
  substituted id.
- `RitoArtifact.terminalExtent` is removed; it was always true once a
  revision was created complete.
- `RitoAdjacentAvailability` loses `pending` and `blocked`, leaving
  `available`, `chapterBoundary` and `terminal`, and their wire tags
  renumbered.
- `RitoSearchResponse.scopeComplete` is removed; a search always covers
  the whole book.
- Every `V1` suffix leaves the Dart API, matching the engine and the C
  ABI. The names are otherwise unchanged.

### Taps resolve against hit entries

`RitoHitResolver` resolves taps against the artifact's hit entries — the
engine's own account of links, note anchors (with their footnote key and
pending state) and images, in display-list space. Hosts no longer read
semantics off what they paint; a link's text band widens by `linkSlack`
for coarse pointers and a link wrapping an image resolves as the link.

A painted text run carries the enclosing link's `href` again, and a hit
entry carries the image's alt text. 0.2.0's fragment cutover shipped both
as null, so a host resolving taps saw no links — a tap on a note anchor
fell through to the image viewer.

### Protocol

`RitoArtifactDecoder.protocolVersion` is 5 (was 3). A hand-written
decoder must follow every step: the display list became a primitive
list, version 4 removed the work record from artifact and adjacent
requests, and version 5 removed the artifact's terminal-extent flag and
the search response's scope flag and renumbered the adjacent
availability tags.

### Not breaking

A paginated book keeps its page table rather than its pages, so a
2624-page book paginates in 239 MB instead of 471 and a whole-book
search runs in 94 ms instead of 1888.

## 0.2.0 - 2026-08-29

- Chapter-local pagination builds the whole target chapter in one pass:
  backward cross-chapter turns land directly on the previous chapter's final
  page with no cooperative-retry loop, and background whole-book pagination
  publishes the book page count from the first candidate.
- Opening without a `pinnedFontPolicy` now fails closed (breaking): the
  fragment engine shapes with pinned faces only, which is what keeps pages
  identical across platforms.
- An open locator that no longer resolves degrades sourcePoint → progression →
  chapter start instead of refusing the book; `matchedBy` reports what
  actually resolved.
- Search hits on fragment-paginated books carry durable source locators again.
- The display protocol covers explicit `background-size` axes, border edge
  widths, and engine-computed inline box extents with open/close flags.
- The canvas pen matches the browser pen's measured geometry: CSS
  Backgrounds §5.5 radius overlap scaling, binary border bands with the
  browser's dash/dot cadences and double sub-lines, horizontal rules through
  the same border model, text shadows composited under the glyph at its own
  origin, and whole-pixel inline box edges. Residual differences are
  rasterizer-kernel classes, pinned by the paint-parity budget gate.
- EXIF quarter-turned JPEGs validate against the engine's presented dimensions
  (a rotated plate no longer fails artifact preparation).
- A failing image degrades to a recorded absence instead of blocking the page
  turn: `resolveImage` now returns null for it (breaking), the fault is
  reported through `FlutterError`, and the lease lists it in `failedImages`.

## 0.1.0 - 2026-07-31

- Introduce the Flutter adapter for Rito's native EPUB reader protocol, with
  typed artifact/display-list decoding and `CustomPainter` replay.
- Add isolate-backed reader sessions for open, seek, reflow, adjacent turns,
  background pagination, resource reads, search, and text-range geometry.
- Add explicit artifact ownership, latest-wins cancellation, prepared font and
  image resources, bounded caches, and page-turn-safe lifecycle handling.
- Add Native Assets builds for Android, iOS, macOS, Linux, and Windows from the
  pinned `rito-ffi` Rust source included in the published package.
- Add Canvas paint parity for typed colors, borders, radii, shadows,
  backgrounds, images, inline decoration, ruby, and font envelopes.

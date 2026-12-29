# @ritojs/pack

## 4.4.0

### Minor Changes

- 064733c: Books with faults a browser forgives open and show what they have. A linked stylesheet the book does not have is left out, only a document's preferred stylesheet set applies (an alternate one failed the book), `media` binds a sheet to its medium, CSS escapes are read, a spine item the manifest does not list is passed over, and an archive footer that miscounts its entries no longer reads as a split archive. A chapter that is not well-formed XML is read the way an HTML parser reads it: one attribute without a value used to leave the whole chapter blank. A table of contents entry or link whose anchor the chapter does not have goes to the chapter's start. `checkPublication()` finds such books readable, and lists the stylesheets and spine items left out in `problems`.

## 4.3.0

No changes in this release.

## 4.2.0

No changes in this release.

## 4.1.0

No changes in this release.

## 4.0.0

No changes in this release.

## 3.2.1

No changes in this release.

## 3.2.0

No changes in this release.

## 3.1.0

### Minor Changes

- 1182939: New package for servers. `packPublication(epub, { encrypt })` splits an EPUB into the shards a reader opens it from — the skeleton and one shard per image, audio or video file, each `{ id, bytes, key, files }`, whose `{ id, bytes, key }` is what a reader's `loadShards` returns — without a Rust toolchain. `checkPublication(epub)` says whether the reader can read a book: unreadable with the error the reader fails on (the archive or package document does not open, a listed chapter or font cannot be read, a chapter links a stylesheet the package lacks), or readable with the files it shows degraded (a chapter whose XHTML does not parse shows no content; a listed stylesheet, font or image the archive lacks is left out). Both run the engine's own code as WASM, each call on a worker thread of its own, so the caller's event loop keeps serving and the memory is released when the call ends. The `rito-pack` command packs a book into a directory (`skeleton.rshd`, `shards/`, `manifest.json`, and `keys.json` with `--encrypt`) or checks one with `--check`. Image, audio and video shards are now deflated at a lower level: packing takes half the CPU time it did, for shards 0.6% larger.

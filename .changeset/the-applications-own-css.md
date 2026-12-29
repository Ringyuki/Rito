---
'@ritojs/core': minor
'@ritojs/kit': minor
'@ritojs/react': minor
---

`userStylesheet`, in the reader's options and in `setTypography()`, is CSS of the application's own, cascaded as a browser cascades a user stylesheet: a declaration marked `!important` outranks the book's, `style` attributes included, and any other yields to it. A book is laid out as its CSS asks, so this is where an application changes that: `p, p * { text-wrap-mode: wrap !important }` wraps the paragraphs of a book that asked for `white-space: nowrap`, which otherwise run off the page as they do in a browser.

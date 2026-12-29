---
'@ritojs/kit': patch
---

Pages show at their size in Firefox on a screen whose pixel ratio is not 1 (a scaled or high-density display, or a zoomed page). They came out magnified by the ratio and cut off at the canvas's edges: Firefox does not apply a canvas's `zoom` to what it holds.

---
'@ritojs/core': minor
---

`preloadReaderRuntime()` loads the engine too, not only the reader's code, and `onProgress` hears how far its download is. The download is started over when it breaks or brings nothing for 15 seconds; a page whose engine stopped arriving used to wait on it forever.

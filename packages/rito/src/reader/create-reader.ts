import type { Reader, ReaderOptions, ReaderPublication } from './instance';
import type { PreloadReaderRuntimeOptions } from './model';

export async function createReader(
  data: ReaderPublication,
  canvas: HTMLCanvasElement | OffscreenCanvas,
  options: ReaderOptions,
): Promise<Reader> {
  const binding = await import('../bindings/browser/session-reader/reader');
  return binding.createReader(data, canvas, options);
}
/**
 * Loads the reader's code and its engine ahead of the first book, so opening
 * one waits for neither. The engine is the largest file a reader loads: its
 * download is started over when it breaks or stops, and `onProgress` hears
 * how far it is. Rejects when it cannot be loaded; opening a book tries again.
 */
export async function preloadReaderRuntime(
  options: PreloadReaderRuntimeOptions = {},
): Promise<void> {
  await Promise.all([
    import('../bindings/browser/session-reader/reader'),
    import('../bindings/browser/engine-module').then(({ engineModuleReady }) =>
      engineModuleReady(options.onProgress),
    ),
  ]);
}

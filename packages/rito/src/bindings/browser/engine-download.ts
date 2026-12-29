import type { ReaderRuntimeProgress } from '../../reader/model';

/** No byte for this long means the connection is dead, however open it looks. */
const STALL_MS = 15_000;
/** The waits before the attempts after the first. */
const RETRY_DELAYS_MS: readonly number[] = [500, 2_000, 5_000];

export interface EngineFile {
  readonly url: URL;
  readonly byteLength: number;
}

/** The server answered, and its answer will not change by asking again. */
class EngineFileRefusedError extends Error {
  override readonly name = 'EngineFileRefusedError';
}

/**
 * Downloads the engine's file for `instantiate`, which asks for the response
 * when it needs one and compiles it as it arrives. A download that breaks or
 * stops partway is started over a few times before it fails: the file is the
 * largest a reader loads, and a phone changes networks under it.
 */
export async function downloadEngine<T>(
  file: EngineFile,
  instantiate: (download: () => Promise<Response | ArrayBuffer>) => Promise<T>,
  onProgress: (progress: ReaderRuntimeProgress) => void,
): Promise<T> {
  for (let attempt = 0; ; attempt += 1) {
    try {
      return await downloadOnce(file, instantiate, onProgress);
    } catch (error) {
      const delay = RETRY_DELAYS_MS[attempt];
      if (delay === undefined || !isWorthRetrying(error)) throw error;
      await new Promise((resume) => setTimeout(resume, delay));
    }
  }
}

function isWorthRetrying(error: unknown): boolean {
  // A page that may not run WebAssembly at all has no `WebAssembly`.
  return !(error instanceof EngineFileRefusedError) && typeof WebAssembly !== 'undefined';
}

async function downloadOnce<T>(
  file: EngineFile,
  instantiate: (download: () => Promise<Response | ArrayBuffer>) => Promise<T>,
  onProgress: (progress: ReaderRuntimeProgress) => void,
): Promise<T> {
  const connection = new AbortController();
  let stalled: Error | undefined;
  let timer: ReturnType<typeof setTimeout> | undefined;
  const heard = (): void => {
    clearTimeout(timer);
    timer = setTimeout(() => {
      stalled = new Error(`The engine's download stopped for ${String(STALL_MS)} ms`);
      connection.abort(stalled);
    }, STALL_MS);
  };
  const finished = (): void => {
    clearTimeout(timer);
  };
  const respond = async (): Promise<Response | ArrayBuffer> => {
    heard();
    const response = await fetch(file.url, { signal: connection.signal });
    if (!response.ok) {
      const message = `The engine's file could not be loaded (HTTP ${String(response.status)})`;
      throw response.status >= 500 || response.status === 429
        ? new Error(message)
        : new EngineFileRefusedError(message);
    }
    void countBytes(response.clone(), (loaded) => {
      heard();
      onProgress({ loaded, total: file.byteLength });
    }).then(finished, finished);
    // A page can have wrapped `fetch` so that its answer is no `Response`
    // of this page's, which the streaming compiler refuses.
    return response instanceof Response ? response : (response as Response).arrayBuffer();
  };
  try {
    return await instantiate(respond);
  } catch (error) {
    throw stalled ?? error;
  } finally {
    finished();
  }
}

/** Reads a copy of the body beside the compiler, which reads the response itself. */
async function countBytes(copy: Response, onBytes: (loaded: number) => void): Promise<void> {
  const reader = copy.body?.getReader();
  if (!reader) return;
  let loaded = 0;
  onBytes(loaded);
  for (;;) {
    const { done, value } = await reader.read();
    if (done) return;
    loaded += value.byteLength;
    onBytes(loaded);
  }
}

import { initRitoCoreWasm, ritoCoreWasmFile } from '@ritojs/core-wasm';

import type { ReaderRuntimeProgress } from '../../reader/model';
import { downloadEngine } from './engine-download';

let ready: Promise<unknown> | undefined;
const progressListeners = new Set<(progress: ReaderRuntimeProgress) => void>();

/**
 * The engine's module, instantiated once for the page: every session and
 * every page turn runs on the one instance. Two instantiations started
 * together would each replace the module the bindings call into, and what
 * one had made would be read in the other's memory.
 */
export function engineModuleReady(
  onProgress?: (progress: ReaderRuntimeProgress) => void,
): Promise<unknown> {
  ready ??= downloadEngine(ritoCoreWasmFile, instantiate, reportProgress).catch(
    (error: unknown) => {
      ready = undefined;
      throw error;
    },
  );
  if (!onProgress) return ready;
  progressListeners.add(onProgress);
  return ready.finally(() => {
    progressListeners.delete(onProgress);
  });
}

function instantiate(download: () => Promise<Response | ArrayBuffer>): Promise<unknown> {
  // The bindings await what they are given only when they hold no engine
  // yet; one instantiated some other way is not downloaded again.
  const response: PromiseLike<Response | ArrayBuffer> = {
    then: (resolve, reject) => download().then(resolve, reject),
  };
  return initRitoCoreWasm({ module_or_path: response as Promise<Response | ArrayBuffer> });
}

function reportProgress(progress: ReaderRuntimeProgress): void {
  for (const listener of progressListeners) listener(progress);
}

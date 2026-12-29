import { describe, expect, it, vi } from 'vitest';

const binding = vi.hoisted(() => ({
  createReader: vi.fn(() => Promise.resolve({ session: true })),
}));
vi.mock('../../src/bindings/browser/session-reader/reader', () => binding);
const engine = vi.hoisted(() => ({
  engineModuleReady: vi.fn((_onProgress?: unknown) => Promise.resolve()),
}));
vi.mock('../../src/bindings/browser/engine-module', () => engine);

import { createReader, preloadReaderRuntime } from '../../src/reader/create-reader';

describe('root reader facade', () => {
  it('opens a book on the session reader', async () => {
    const data = new ArrayBuffer(0);
    const canvas = {} as HTMLCanvasElement;
    const options = { width: 1, height: 1 } as never;
    const reader = await createReader(data, canvas, options);
    expect(reader).toEqual({ session: true });
    expect(binding.createReader).toHaveBeenCalledWith(data, canvas, options);
  });

  it('loads the reader and its engine ahead of a book without opening one', async () => {
    const onProgress = vi.fn();
    await preloadReaderRuntime({ onProgress });
    expect(engine.engineModuleReady).toHaveBeenCalledExactlyOnceWith(onProgress);
    expect(binding.createReader).toHaveBeenCalledOnce();
  });

  it('says when the engine could not be loaded', async () => {
    engine.engineModuleReady.mockRejectedValueOnce(new Error('offline'));
    await expect(preloadReaderRuntime()).rejects.toThrow('offline');
  });
});

import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

const FILE = { url: new URL('https://book.test/engine.wasm'), byteLength: 6 };
const engine = vi.hoisted(() => ({
  instantiated: false,
  /** What the bindings were given to instantiate from, each time they asked. */
  received: [] as unknown[],
}));

vi.mock('@ritojs/core-wasm', () => ({
  ritoCoreWasmFile: FILE,
  initRitoCoreWasm: async ({ module_or_path }: { module_or_path: Promise<unknown> }) => {
    if (engine.instantiated) return;
    const source = await module_or_path;
    engine.received.push(source);
    // The streaming compiler reads the body itself and fails when it breaks.
    if (source instanceof Response) await source.arrayBuffer();
    engine.instantiated = true;
  },
}));

type Module = typeof import('../../src/bindings/browser/engine-module');
let engineModuleReady: Module['engineModuleReady'];

/** A response whose body the test feeds chunk by chunk. */
function slowResponse(signal: AbortSignal | null | undefined): {
  response: Response;
  send: (bytes: number) => void;
  end: () => void;
  break: () => void;
} {
  let controller!: ReadableStreamDefaultController<Uint8Array>;
  const body = new ReadableStream<Uint8Array>({
    start(created) {
      controller = created;
    },
  });
  signal?.addEventListener('abort', () => {
    controller.error(signal.reason);
  });
  return {
    response: new Response(body, { headers: { 'content-type': 'application/wasm' } }),
    send: (bytes) => {
      controller.enqueue(new Uint8Array(bytes));
    },
    end: () => {
      controller.close();
    },
    break: () => {
      controller.error(new TypeError('Load failed'));
    },
  };
}

const whole = (): Response => new Response(new Uint8Array(6));
const fetches = vi.fn<typeof fetch>();

beforeEach(async () => {
  vi.useFakeTimers();
  vi.resetModules();
  engine.instantiated = false;
  engine.received = [];
  fetches.mockReset();
  vi.stubGlobal('fetch', fetches);
  ({ engineModuleReady } = await import('../../src/bindings/browser/engine-module'));
});

afterEach(() => {
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

describe('the engine’s download', () => {
  it('compiles the file as it arrives and says how much of it has', async () => {
    const heard: unknown[] = [];
    let slow!: ReturnType<typeof slowResponse>;
    fetches.mockImplementation((_url, init) => {
      slow = slowResponse(init?.signal);
      return Promise.resolve(slow.response);
    });
    const ready = engineModuleReady((progress) => heard.push(progress));
    await vi.advanceTimersByTimeAsync(0);
    slow.send(2);
    await vi.advanceTimersByTimeAsync(0);
    slow.send(4);
    slow.end();
    await ready;
    expect(engine.received).toEqual([slow.response]);
    expect(heard).toEqual([
      { loaded: 0, total: 6 },
      { loaded: 2, total: 6 },
      { loaded: 6, total: 6 },
    ]);
  });

  it('is made once for everyone who waits for it', async () => {
    fetches.mockImplementation(() => Promise.resolve(whole()));
    await Promise.all([engineModuleReady(), engineModuleReady()]);
    await engineModuleReady();
    expect(fetches).toHaveBeenCalledOnce();
  });

  it('does not download an engine the page holds already', async () => {
    engine.instantiated = true;
    await engineModuleReady();
    expect(fetches).not.toHaveBeenCalled();
  });

  it('starts over when the connection breaks', async () => {
    fetches.mockRejectedValueOnce(new TypeError('Failed to fetch'));
    fetches.mockImplementationOnce((_url, init) => {
      const slow = slowResponse(init?.signal);
      slow.send(3);
      queueMicrotask(slow.break);
      return Promise.resolve(slow.response);
    });
    fetches.mockResolvedValueOnce(whole());
    const ready = engineModuleReady();
    await vi.advanceTimersByTimeAsync(2_500);
    await ready;
    expect(fetches).toHaveBeenCalledTimes(3);
  });

  it('starts over when nothing arrives for a while, and only then', async () => {
    let slow!: ReturnType<typeof slowResponse>;
    fetches.mockImplementationOnce((_url, init) => {
      slow = slowResponse(init?.signal);
      return Promise.resolve(slow.response);
    });
    fetches.mockResolvedValueOnce(whole());
    const ready = engineModuleReady();
    // A slow download is let be for as long as it moves.
    for (let sent = 0; sent < 4; sent += 1) {
      await vi.advanceTimersByTimeAsync(14_000);
      slow.send(1);
    }
    await vi.advanceTimersByTimeAsync(14_000);
    expect(fetches).toHaveBeenCalledOnce();
    await vi.advanceTimersByTimeAsync(2_000);
    await ready;
    expect(fetches).toHaveBeenCalledTimes(2);
  });

  it('gives up after a few attempts, and a later call tries again', async () => {
    fetches.mockRejectedValue(new TypeError('Failed to fetch'));
    const failed = expect(engineModuleReady()).rejects.toThrow('Failed to fetch');
    await vi.advanceTimersByTimeAsync(10_000);
    await failed;
    expect(fetches).toHaveBeenCalledTimes(4);

    fetches.mockReset();
    fetches.mockResolvedValue(whole());
    await engineModuleReady();
    expect(fetches).toHaveBeenCalledOnce();
  });

  it('does not ask again for a file the server does not have', async () => {
    fetches.mockResolvedValue(new Response(null, { status: 404 }));
    await expect(engineModuleReady()).rejects.toThrow('HTTP 404');
    expect(fetches).toHaveBeenCalledOnce();

    fetches.mockReset();
    fetches.mockResolvedValueOnce(new Response(null, { status: 503 }));
    fetches.mockResolvedValueOnce(whole());
    const ready = engineModuleReady();
    await vi.advanceTimersByTimeAsync(1_000);
    await ready;
    expect(fetches).toHaveBeenCalledTimes(2);
  });

  it('hands over bytes when the page’s fetch answers with a response of its own making', async () => {
    // As an in-app browser that wraps `fetch` does.
    const foreign = {
      ok: true,
      status: 200,
      clone: () => whole(),
      arrayBuffer: () => Promise.resolve(new ArrayBuffer(6)),
    };
    fetches.mockResolvedValue(foreign as unknown as Response);
    await engineModuleReady();
    expect(engine.received[0]).toBeInstanceOf(ArrayBuffer);
  });
});

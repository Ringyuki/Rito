import { copyFile, mkdir, writeFile } from 'node:fs/promises';

import {
  ENGINE_FILE_DECLARATION,
  engineFileExport,
  readerSessionRuntimeExports,
  runtimeModules,
  sharedDeclarations,
} from './emitted-sources.mjs';

// Stands in for the real build where no Rust toolchain exists: the same
// JavaScript runtime and declarations, and a WASM module that says it is
// missing the moment a session is opened on it.
const dist = new URL('../dist/', import.meta.url);
const UNAVAILABLE =
  'Rito core WASM is unavailable in the placeholder build; run the real WASM build';

await mkdir(dist, { recursive: true });
await Promise.all(
  runtimeModules.map((name) =>
    copyFile(new URL(`../src/${name}`, import.meta.url), new URL(name, dist)),
  ),
);

const declarations = await sharedDeclarations((path) => new URL(`../src/${path}`, import.meta.url));
const runtimeExports = readerSessionRuntimeExports();
await writeFile(new URL('decoder.mjs', dist), [...runtimeExports, ''].join('\n'));
await writeFile(
  new URL('index.mjs', dist),
  [
    ...runtimeExports,
    engineFileExport(0),
    '',
    'export async function initRitoCoreWasm() {',
    `  throw new Error(${JSON.stringify(UNAVAILABLE)});`,
    '}',
    '',
    'export function initRitoCoreWasmSync() {',
    `  throw new Error(${JSON.stringify(UNAVAILABLE)});`,
    '}',
    '',
    'export class RitoReaderSession {',
    '  constructor() {',
    `    throw new Error(${JSON.stringify(UNAVAILABLE)});`,
    '  }',
    '}',
    '',
    'export class RitoPaperTurn {',
    '  constructor() {',
    `    throw new Error(${JSON.stringify(UNAVAILABLE)});`,
    '  }',
    '}',
    '',
    'export class RitoTurnController {',
    '  constructor() {',
    `    throw new Error(${JSON.stringify(UNAVAILABLE)});`,
    '  }',
    '}',
    '',
    'export class RitoTurnMotion {',
    '  constructor() {',
    `    throw new Error(${JSON.stringify(UNAVAILABLE)});`,
    '  }',
    '}',
    '',
  ].join('\n'),
);
await writeFile(
  new URL('index.d.mts', dist),
  [
    declarations,
    ENGINE_FILE_DECLARATION,
    'export declare function initRitoCoreWasm(options?: { module_or_path?: unknown }): Promise<unknown>;',
    "export declare const RitoReaderSession: RitoReaderSessionWorkerHandlerDependencies['RitoReaderSession'];",
    'export declare const RitoPaperTurn: RitoPaperTurnClass;',
    'export declare const RitoTurnMotion: RitoTurnMotionClass;',
    'export declare const RitoTurnController: RitoTurnControllerClass;',
    'export declare function initRitoCoreWasmSync(options: { module: BufferSource }): unknown;',
    '',
  ].join('\n'),
);
await writeFile(new URL('decoder.d.mts', dist), [declarations, ''].join('\n'));
await writeFile(
  new URL('rito_pack.js', dist),
  [
    `const UNAVAILABLE = ${JSON.stringify(UNAVAILABLE)};`,
    'export function initSync() {',
    '  throw new Error(UNAVAILABLE);',
    '}',
    'export function packPublication() {',
    '  throw new Error(UNAVAILABLE);',
    '}',
    'export function checkPublication() {',
    '  throw new Error(UNAVAILABLE);',
    '}',
    '',
  ].join('\n'),
);
await copyFile(
  new URL('../src/rito-pack-placeholder.d.ts', import.meta.url),
  new URL('rito_pack.d.ts', dist),
);

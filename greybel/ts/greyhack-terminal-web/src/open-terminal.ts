import { Transport } from 'duplex-core';
import { MessageTargetDriver, type MessageTarget } from 'duplex-driver-worker';
import { serveWasm, type WasmSource } from 'wasm-host/worker';

import { TerminalPage } from './terminal-page.js';
import TerminalWorker from './worker.ts?worker&inline';

export function openTerminal(
  canvas: HTMLCanvasElement,
  program: MessageTarget | Transport,
  wasm: WasmSource | PromiseLike<WasmSource>
): TerminalPage {
  const worker = new TerminalWorker();

  serveWasm(worker, wasm);

  return new TerminalPage(
    canvas,
    worker,
    program instanceof Transport ? program : new Transport(new MessageTargetDriver(program))
  );
}

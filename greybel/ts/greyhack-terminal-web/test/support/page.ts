const PIXEL_LIMIT = 8;

import { MessageTargetDriver } from 'duplex-driver-worker';
import { Output, OutputBatch, ProgramChannel } from 'greybel-io-web/program';

import type { Image, LineLimits, Scene, TerminalPage } from '../../src/index.js';

export interface Difference {
  readonly mean: number;
  readonly max: number;
  readonly overLimit: number;
}

let openedConnection: { readonly terminal: TerminalPage; readonly program: ProgramChannel } | undefined;

let expectedDraw: Promise<unknown> | undefined;

function awaitFrame(): Promise<void> {
  return new Promise((resolve) => requestAnimationFrame(() => resolve()));
}

function getConnection(): NonNullable<typeof openedConnection> {
  if (openedConnection === undefined) throw new Error('the terminal is not open');

  return openedConnection;
}

let lastScene: Scene | undefined;

function showsText(drawing: Scene | Image): boolean {
  if ('meshes' in drawing) return drawing.meshes.length > 0;

  const { rgba } = drawing;

  for (let index = 4; index < rgba.length; index += 4) {
    if (rgba[index] !== rgba[0] || rgba[index + 1] !== rgba[1] || rgba[index + 2] !== rgba[2]) return true;
  }

  return false;
}

async function waitForTextDraw(): Promise<Scene | Image> {
  for (;;) {
    const drawing = await getConnection().terminal.waitForDraw();

    if (showsText(drawing)) return drawing;
  }
}

export function getVertexBytes(): number {
  return lastScene?.meshes.reduce((sum, mesh) => sum + mesh.vertices.length, 0) ?? 0;
}

export function expectDraw(): void {
  expectedDraw = getConnection().terminal.waitForDraw();
}

export async function awaitDraw(): Promise<void> {
  await expectedDraw;
  await awaitFrame();
}

/** `wasm` is base64-encoded WebAssembly. */
export async function open(wasm: string): Promise<void> {
  const { port1, port2 } = new MessageChannel();
  const bytes = Uint8Array.from(atob(wasm), (character) => character.charCodeAt(0));

  const page = greyhackTerminalWeb.openTerminal(document.getElementById('terminal') as HTMLCanvasElement, port1, bytes);
  const recordDraws = (): void => {
    void page.waitForDraw().then((drawing) => {
      if ('meshes' in drawing) lastScene = drawing;
      recordDraws();
    });
  };

  recordDraws();

  const channel = new ProgramChannel(new MessageTargetDriver(port2));

  await new Promise<void>((resolve) => channel.subscribeAck(() => resolve()));
  openedConnection = { terminal: page, program: channel };
}

export async function print(text: string): Promise<void> {
  const textDraw = waitForTextDraw();

  await getConnection().program.send(
    new OutputBatch({ entries: [new Output.Print({ text, newLine: false, replace: false })] })
  );
  await textDraw;
  await awaitFrame();
}

async function decodePixels(image: string): Promise<Uint8ClampedArray> {
  const imageElement = document.createElement('img');

  imageElement.src = `data:image/png;base64,${image}`;
  await imageElement.decode();

  const context = new OffscreenCanvas(imageElement.width, imageElement.height).getContext('2d')!;

  context.drawImage(imageElement, 0, 0);

  return context.getImageData(0, 0, imageElement.width, imageElement.height).data;
}

export function setLineLimits(limits: LineLimits.Fields | undefined): void {
  getConnection().terminal.setLineLimits(limits);
}

export async function compare(shot: string, capture: string): Promise<Difference> {
  const [shotPixels, capturePixels] = await Promise.all([decodePixels(shot), decodePixels(capture)]);
  let sum = 0;
  let max = 0;
  let overLimit = 0;

  for (let index = 0; index < shotPixels.length; index += 4) {
    let pixel = 0;

    for (let channel = 0; channel < 3; channel++) {
      const difference = Math.abs(shotPixels[index + channel]! - capturePixels[index + channel]!);

      sum += difference;
      pixel = Math.max(pixel, difference);
    }

    max = Math.max(max, pixel);
    if (!(pixel > PIXEL_LIMIT)) continue;
    overLimit++;
  }

  const count = shotPixels.length / 4;

  return { mean: sum / (count * 3), max, overLimit: overLimit / count };
}

import { WorkerHost, type WorkerLike } from 'duplex-driver-worker';
import type { Transport } from 'duplex-core';
import { Io, IoPeer } from 'greybel-io-web';

import {
  LineLimits,
  PageChannel,
  PageRouter,
  Scroll,
  SetLineLimits,
  type Image,
  type Redraw,
  type Scene,
  type ScreenText
} from './page.generated.js';
import { CanvasPainter } from './painter/canvas.js';
import type { TerminalPainter } from './painter/terminal.js';
import { WebGlPainter } from './painter/webgl.js';
import { RenderError } from './webgl/render-error.js';

export class TerminalPage {
  readonly #canvas: HTMLCanvasElement;
  readonly #painter: TerminalPainter;
  readonly #host: WorkerHost<{ view: PageChannel }>;
  readonly #resizeObserver: ResizeObserver;

  #drawListeners: ((frame: Scene | Image) => void)[] = [];
  #textListeners: ((text: string) => void)[] = [];

  #frame: number | undefined;
  #lastFrame: Scene | Image | undefined;
  #isDrawing = false;

  #isStale = false;
  #isClosed = false;

  readonly #onWheel = (event: WheelEvent) => {
    event.preventDefault();
    void this.#host.channels.view.send(new Scroll({ delta: event.deltaY }));
    this.#requestDraw();
  };

  /** @throws {RenderError} The canvas has neither a WebGL2 nor a 2D context. */
  constructor(canvas: HTMLCanvasElement, worker: WorkerLike, program: Transport) {
    this.#canvas = canvas;
    this.#host = new WorkerHost(
      worker,
      {
        view: {
          channelClass: PageChannel,
          routers: [
            new ViewEventRouter(
              () => this.#requestDraw(),
              (text) => {
                for (const listener of this.#textListeners) listener(text);
              }
            )
          ]
        }
      },
      { relays: [{ transport: program, protocol: Io, peer: IoPeer.Page }] }
    );

    const painter = WebGlPainter.create(canvas, this.#host.channels.view) ?? CanvasPainter.create(canvas);

    if (painter === undefined) {
      this.#host.close();
      throw new RenderError('the canvas has neither a WebGL2 nor a 2D context');
    }

    this.#painter = painter;
    this.#resizeObserver = new ResizeObserver(() => this.#requestDraw());
    this.#resizeObserver.observe(canvas);
    canvas.addEventListener('wheel', this.#onWheel, { passive: false });
    this.#requestDraw();
  }

  /** `undefined` splits them as the game does. */
  setLineLimits(limits: LineLimits.Fields | undefined): void {
    void this.#host.channels.view.send(
      new SetLineLimits({ limits: limits === undefined ? undefined : new LineLimits(limits) })
    );
  }

  /** Calls `listener` with the shown text after each output batch, without the terminal extension's command lines. */
  addTextListener(listener: (text: string) => void): void {
    this.#textListeners.push(listener);
  }

  /** Resolves with the next draw that starts after this call, so it shows everything shown so far. */
  waitForDraw(): Promise<Scene | Image> {
    return new Promise((resolve) => this.#drawListeners.push(resolve));
  }

  /** Draws the current screen now rather than on its next change, and resolves with that draw. */
  redraw(): Promise<Scene | Image> {
    const draw = this.waitForDraw();

    this.#requestDraw();

    return draw;
  }

  getFrame(): Scene | Image | undefined {
    return this.#lastFrame;
  }

  close(): void {
    if (this.#isClosed) return;
    this.#isClosed = true;
    if (this.#frame !== undefined) cancelAnimationFrame(this.#frame);
    this.#resizeObserver.disconnect();
    this.#canvas.removeEventListener('wheel', this.#onWheel);
    this.#host.close();
    this.#painter.delete();
  }

  #requestDraw(): void {
    if (this.#isClosed || this.#frame !== undefined) return;
    if (this.#isDrawing) {
      this.#isStale = true;

      return;
    }

    this.#frame = requestAnimationFrame(() => {
      this.#frame = undefined;
      void this.#draw();
    });
  }

  async #draw(): Promise<void> {
    const listeners = this.#drawListeners;

    this.#drawListeners = [];
    this.#isDrawing = true;
    try {
      const frame = await this.#painter.paint(this.#host.channels.view, {
        width: Math.max(this.#canvas.clientWidth, 1),
        height: Math.max(this.#canvas.clientHeight, 1),
        pixelRatio: devicePixelRatio
      });

      if (this.#isClosed) return;

      this.#lastFrame = frame;
      for (const listener of listeners) listener(frame);
    } catch (error) {
      if (this.#isClosed) return;
      console.error('greyhack-terminal-web:', error);
    } finally {
      this.#isDrawing = false;
      if (this.#isStale) {
        this.#isStale = false;
        this.#requestDraw();
      }
    }
  }
}

class ViewEventRouter extends PageRouter {
  readonly #redraw: () => void;
  readonly #showText: (text: string) => void;

  constructor(redraw: () => void, showText: (text: string) => void) {
    super();
    this.#redraw = redraw;
    this.#showText = showText;
  }

  override handleRedraw(_message: Redraw): void {
    this.#redraw();
  }

  override handleScreenText(message: ScreenText): void {
    this.#showText(message.text);
  }
}

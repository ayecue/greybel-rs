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
  type Scene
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

  #frame: number | undefined;
  #isDrawing = false;

  #isStale = false;
  #isClosed = false;

  readonly #onWheel = (event: WheelEvent) => {
    event.preventDefault();
    void this.#host.channels.view.send(new Scroll({ delta: event.deltaY }));
    this.#requestDraw();
  };

  /**
   * Draws with WebGL2 like the game, or with the image the worker draws in software when the canvas has no WebGL2
   * context.
   *
   * @throws {RenderError} The canvas has neither a WebGL2 nor a 2D context.
   */
  constructor(canvas: HTMLCanvasElement, worker: WorkerLike, program: Transport) {
    this.#canvas = canvas;
    this.#host = new WorkerHost(
      worker,
      { view: { channelClass: PageChannel, routers: [new RedrawRouter(() => this.#requestDraw())] } },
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

  /** Splits long output lines by `limits`, as greyhack-customizable-output does; `undefined` splits them as the game does. */
  setLineLimits(limits: LineLimits.Fields | undefined): void {
    void this.#host.channels.view.send(
      new SetLineLimits({ limits: limits === undefined ? undefined : new LineLimits(limits) })
    );
  }

  /** The next scene drawn with WebGL2, or the next image drawn in software. */
  nextDraw(): Promise<Scene | Image> {
    return new Promise((resolve) => this.#drawListeners.push(resolve));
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
    this.#isDrawing = true;
    try {
      const frame = await this.#painter.paint(this.#host.channels.view, {
        width: Math.max(this.#canvas.clientWidth, 1),
        height: Math.max(this.#canvas.clientHeight, 1),
        pixelRatio: devicePixelRatio
      });

      if (this.#isClosed) return;

      const listeners = this.#drawListeners;

      this.#drawListeners = [];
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

class RedrawRouter extends PageRouter {
  readonly #redraw: () => void;

  constructor(redraw: () => void) {
    super();
    this.#redraw = redraw;
  }

  override onRedraw(_message: Redraw): void {
    this.#redraw();
  }
}

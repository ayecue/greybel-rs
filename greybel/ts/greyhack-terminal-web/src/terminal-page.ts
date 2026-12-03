import { WorkerHost, type WorkerLike } from 'duplex-driver-worker';
import type { Transport } from 'duplex-core';
import { Io, IoPeer } from 'greybel-io-web';

import { CANVAS_BAR_HEIGHT } from './canvas-collapse.js';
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
  readonly #canvasBar = document.createElement('div');
  readonly #canvasToggle = document.createElement('button');
  readonly #canvasIcon = document.createElement('span');
  readonly #canvasDot = document.createElement('span');
  readonly #canvasVisibilityObserver = new MutationObserver(() => this.#updateCanvasBar());

  #canvasCollapse = false;
  #hasCanvasPresent = false;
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

  readonly #onCanvasToggle = () => {
    this.#canvasCollapse = !this.#canvasCollapse;
    if (!this.#canvasCollapse) this.#hasCanvasPresent = false;
    this.#updateCanvasBar();
    this.#requestDraw();
  };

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
    this.#canvasVisibilityObserver.observe(canvas, { attributes: true, attributeFilter: ['hidden'] });
    canvas.addEventListener('wheel', this.#onWheel, { passive: false });
    this.#configureCanvasBar();
    this.#requestDraw();
  }

  /** `undefined` splits them as the game does. */
  setLineLimits(limits: LineLimits.Fields | undefined): void {
    void this.#host.channels.view.send(
      new SetLineLimits({ limits: limits === undefined ? undefined : new LineLimits(limits) })
    );
  }

  /** Without the terminal extension's command lines. */
  addTextListener(listener: (text: string) => void): void {
    this.#textListeners.push(listener);
  }

  /** Resolves with the next draw that starts after this call. */
  awaitDraw(): Promise<Scene | Image> {
    return new Promise((resolve) => this.#drawListeners.push(resolve));
  }

  redraw(): Promise<Scene | Image> {
    const draw = this.awaitDraw();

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
    this.#canvasVisibilityObserver.disconnect();
    this.#canvas.removeEventListener('wheel', this.#onWheel);
    this.#canvasBar.remove();
    this.#host.close();
    this.#painter.delete();
  }

  #configureCanvasBar(): void {
    this.#canvasBar.className = 'canvas-collapse';
    Object.assign(this.#canvasBar.style, {
      position: 'absolute',
      zIndex: '1',
      boxSizing: 'border-box',
      height: `${CANVAS_BAR_HEIGHT}px`,
      alignItems: 'center',
      justifyContent: 'center',
      background: '#161616',
      color: '#e9e9e9'
    });
    this.#canvasToggle.type = 'button';
    Object.assign(this.#canvasToggle.style, {
      width: '100%',
      height: '100%',
      padding: '0',
      border: '0',
      background: 'transparent',
      color: 'inherit',
      cursor: 'pointer'
    });
    this.#canvasToggle.addEventListener('click', this.#onCanvasToggle);
    this.#canvasIcon.setAttribute('aria-hidden', 'true');
    this.#canvasDot.className = 'canvas-present-dot';
    this.#canvasDot.setAttribute('aria-hidden', 'true');
    this.#canvasDot.hidden = true;
    Object.assign(this.#canvasDot.style, {
      position: 'absolute',
      top: '5px',
      right: '6px',
      width: '6px',
      height: '6px',
      borderRadius: '50%',
      background: '#ff0000',
      pointerEvents: 'none'
    });
    this.#canvasToggle.append(this.#canvasIcon);
    this.#canvasBar.append(this.#canvasToggle, this.#canvasDot);
  }

  #updateCanvasBar(): void {
    const region = this.#lastFrame?.placements.length === 0 ? undefined : this.#lastFrame?.region;

    if (region === undefined || region === null) {
      this.#hasCanvasPresent = false;
      this.#canvasBar.remove();

      return;
    }

    const parent = this.#canvas.parentElement;

    if (parent === null) return;
    if (!this.#canvasBar.isConnected) {
      if (getComputedStyle(parent).position === 'static') parent.style.position = 'relative';
      this.#canvas.after(this.#canvasBar);
    }

    const isTop = region.textY !== 0;
    let top: number;

    if (this.#canvasCollapse) top = isTop ? 0 : this.#canvas.clientHeight - CANVAS_BAR_HEIGHT;
    else top = isTop ? region.y + region.height : region.y - CANVAS_BAR_HEIGHT;

    const isUp = isTop ? !this.#canvasCollapse : this.#canvasCollapse;
    const title = this.#canvasCollapse ? 'Expand canvas' : 'Collapse canvas';

    this.#canvasBar.style.display = this.#canvas.hidden ? 'none' : 'flex';
    this.#canvasBar.style.left = `${this.#canvas.offsetLeft}px`;
    this.#canvasBar.style.top = `${this.#canvas.offsetTop + top}px`;
    this.#canvasBar.style.width = `${this.#canvas.clientWidth}px`;
    this.#canvasToggle.title = title;
    this.#canvasToggle.setAttribute('aria-label', title);
    this.#canvasToggle.setAttribute('aria-expanded', String(!this.#canvasCollapse));
    this.#canvasIcon.className = `codicon codicon-chevron-${isUp ? 'up' : 'down'}`;
    this.#canvasDot.hidden = !this.#canvasCollapse || !this.#hasCanvasPresent;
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
      const frame = await this.#painter.paint(
        this.#host.channels.view,
        {
          width: Math.max(this.#canvas.clientWidth, 1),
          height: Math.max(this.#canvas.clientHeight, 1),
          pixelRatio: devicePixelRatio
        },
        this.#canvasCollapse
      );

      if (this.#isClosed) return;

      const versions = new Map(this.#lastFrame?.placements.map((canvas) => [canvas.id, canvas.version]));

      if (this.#canvasCollapse && frame.placements.some((canvas) => versions.get(canvas.id) !== canvas.version)) {
        this.#hasCanvasPresent = true;
      }

      this.#lastFrame = frame;
      this.#updateCanvasBar();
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

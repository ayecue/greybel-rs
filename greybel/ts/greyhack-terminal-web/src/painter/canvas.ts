import { Paint, type Image, type PageChannel, type Viewport } from '../page.generated.js';
import type { TerminalPainter } from './terminal.js';

/**
 * Puts the image the worker draws in software on a 2D canvas, for pages without WebGL2, such as virtual machines,
 * remote desktops and blocklisted graphics drivers.
 */
export class CanvasPainter implements TerminalPainter {
  readonly #canvas: HTMLCanvasElement;
  readonly #context: CanvasRenderingContext2D;

  private constructor(canvas: HTMLCanvasElement, context: CanvasRenderingContext2D) {
    this.#canvas = canvas;
    this.#context = context;
  }

  /** The painter of `canvas`; `undefined` when the canvas has no 2D context. */
  static create(canvas: HTMLCanvasElement): CanvasPainter | undefined {
    const context = canvas.getContext('2d', { alpha: false });

    return context === null ? undefined : new CanvasPainter(canvas, context);
  }

  async paint(view: PageChannel, viewport: Viewport.Fields): Promise<Image> {
    const image = await view.send(new Paint(viewport));
    const pixels = new ImageData(new Uint8ClampedArray(image.rgba), image.width, image.height);

    this.#canvas.width = image.width;
    this.#canvas.height = image.height;
    this.#context.putImageData(pixels, 0, 0);

    return image;
  }

  delete(): void {}
}

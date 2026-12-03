import { placeImage } from '../canvas-collapse.js';
import { Paint, type Color, type Image, type PageChannel, type Viewport } from '../page.generated.js';
import type { TerminalPainter } from './terminal.js';

/** For pages without WebGL2, such as virtual machines, remote desktops and blocklisted graphics drivers. */
export class CanvasPainter implements TerminalPainter {
  readonly #canvas: HTMLCanvasElement;
  readonly #context: CanvasRenderingContext2D;
  #background: Color.Fields = { r: 4, g: 8, b: 26, a: 255 };

  private constructor(canvas: HTMLCanvasElement, context: CanvasRenderingContext2D) {
    this.#canvas = canvas;
    this.#context = context;
  }

  /** `undefined` when the `canvas` has no 2D context. */
  static create(canvas: HTMLCanvasElement): CanvasPainter | undefined {
    const context = canvas.getContext('2d', { alpha: false });

    return context === null ? undefined : new CanvasPainter(canvas, context);
  }

  async paint(view: PageChannel, viewport: Viewport.Fields, canvasCollapse: boolean): Promise<Image> {
    const image = await view.send(new Paint(viewport));

    if (image.placements.length === 0) {
      const [r, g, b, a] = image.rgba;

      this.#background = { r: r!, g: g!, b: b!, a: a! };
    }

    const rgba = placeImage(image, this.#background, canvasCollapse);
    const pixels = new ImageData(new Uint8ClampedArray(rgba), image.width, image.height);

    this.#canvas.width = image.width;
    this.#canvas.height = image.height;
    this.#context.putImageData(pixels, 0, 0);

    return image;
  }

  delete(): void {}
}

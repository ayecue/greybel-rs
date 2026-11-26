import type { Image, PageChannel, Scene, Viewport } from '../page.generated.js';

/** Draws the worker's view of the terminal on a canvas. */
export interface TerminalPainter {
  /** Draws the view for `viewport` and returns what was drawn: the scene's meshes, or the image drawn in software. */
  paint(view: PageChannel, viewport: Viewport.Fields): Promise<Scene | Image>;

  delete(): void;
}

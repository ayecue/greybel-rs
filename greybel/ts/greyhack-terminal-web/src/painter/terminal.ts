import type { Image, PageChannel, Scene, Viewport } from '../page.generated.js';

export interface TerminalPainter {
  /** Returns the scene's meshes, or the image drawn in software. */
  paint(view: PageChannel, viewport: Viewport.Fields, canvasCollapse: boolean): Promise<Scene | Image>;

  delete(): void;
}

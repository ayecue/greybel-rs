import type { Image, PageChannel, Scene, Viewport } from '../page.generated.js';

export interface TerminalPainter {
  paint(view: PageChannel, viewport: Viewport.Fields, canvasCollapse: boolean): Promise<Scene | Image>;

  delete(): void;
}

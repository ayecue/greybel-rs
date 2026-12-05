import { Mesh, Scene, type Color, type Image } from './protocol.generated.js';

type Background = Color.Fields;

/** `RegionFrame::BAR_HEIGHT` of greybel-terminal-extension, which lays out the text area below or above the bar. */
export const CANVAS_BAR_HEIGHT = 16;

const VERTEX_STRIDE = 24;
const VERTEX_Y = 4;

export function placeScene(scene: Scene, canvasCollapse: boolean): Scene {
  const { region } = scene;

  if (region === undefined || scene.placements.length === 0) return scene;

  const offset = getTextOffset(region, canvasCollapse);

  const meshes = scene.meshes.map((mesh) => {
    if (offset === 0) return mesh;

    const vertices = new Uint8Array(mesh.vertices);
    const view = new DataView(vertices.buffer);

    for (let index = VERTEX_Y; index < vertices.length; index += VERTEX_STRIDE) {
      view.setFloat32(index, view.getFloat32(index, true) + offset, true);
    }

    return new Mesh({ material: mesh.material, vertices });
  });

  return new Scene({
    frame: scene.frame,
    meshes,
    placements: canvasCollapse ? [] : scene.placements,
    region: canvasCollapse ? undefined : region
  });
}

export function placeImage(image: Image, background: Background, canvasCollapse: boolean): Uint8Array {
  const { region } = image;

  if (region === undefined || image.placements.length === 0) return image.rgba;

  const ratio = image.width / region.width;
  const regionBottom = Math.round((region.y + region.height) * ratio);
  const source = new Uint8Array(image.rgba);
  const target = new Uint8Array(image.width * image.height * 4);
  const fill = (pixels: Uint8Array, left: number, top: number, right: number, bottom: number) => {
    for (let y = top; y < bottom; y++) {
      for (let x = left; x < right; x++) {
        const index = (y * image.width + x) * 4;

        pixels[index] = background.r;
        pixels[index + 1] = background.g;
        pixels[index + 2] = background.b;
        pixels[index + 3] = background.a;
      }
    }
  };

  const rectangles = image.placements.map((canvas) => {
    const left = Math.min(image.width, Math.max(0, Math.round(canvas.x * ratio)));
    const top = Math.min(image.height, Math.max(0, Math.round((region.y + canvas.y) * ratio)));
    const right = Math.max(left, Math.min(image.width, Math.round((canvas.x + canvas.width * canvas.scale) * ratio)));
    const bottom = Math.max(
      top,
      Math.min(image.height, regionBottom, Math.round((region.y + canvas.y + canvas.height * canvas.scale) * ratio))
    );

    return { left, top, right, bottom };
  });

  fill(target, 0, 0, image.width, image.height);
  for (const { left, top, right, bottom } of rectangles) fill(source, left, top, right, bottom);

  const offset = getTextOffset(region, canvasCollapse);

  const pixelOffset = Math.round(offset * ratio);

  for (let targetY = 0; targetY < image.height; targetY++) {
    const sourceY = targetY - pixelOffset;

    if (sourceY < 0 || sourceY >= image.height) continue;

    const sourceIndex = sourceY * image.width * 4;
    const targetIndex = targetY * image.width * 4;

    target.set(source.subarray(sourceIndex, sourceIndex + image.width * 4), targetIndex);
  }

  if (!canvasCollapse) {
    for (const { left, top, right, bottom } of rectangles) {
      for (let y = top; y < bottom; y++) {
        const start = (y * image.width + left) * 4;
        const count = (right - left) * 4;

        target.set(image.rgba.subarray(start, start + count), start);
      }
    }
  }

  return target;
}

/** A collapsed region at the top gives its place to the text, which then starts below the bar. */
function getTextOffset(region: { textY: number }, canvasCollapse: boolean): number {
  return canvasCollapse && region.textY !== 0 ? CANVAS_BAR_HEIGHT - region.textY : 0;
}

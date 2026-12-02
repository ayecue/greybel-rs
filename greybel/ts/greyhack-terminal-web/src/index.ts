export type { WasmSource } from 'wasm-host/worker';
export { openTerminal } from './open-terminal.js';
export {
  CanvasPlacement,
  CanvasRegion,
  Color,
  DistanceField,
  Frame,
  LineLimits,
  Material,
  Mesh,
  Scene,
  Vector2,
  Vector4,
  type Atlas,
  type Image,
  type TextureSet
} from './protocol.generated.js';
export { RenderError } from './webgl/render-error.js';
export { TerminalPage } from './terminal-page.js';
export type { TextureImage } from './webgl/texture.js';
export { WebGlRenderer } from './webgl/renderer.js';

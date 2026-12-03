export const TERMINAL_EXTENSION_PROGRAM = [
  '#import greybel from "greybel:util"',
  '#import gfx from "greybel:canvas"',
  '#import term from "greybel:terminal"',
  'print("available " + greybel.init)',
  'size = term.size',
  'print("size " + size.width + "x" + size.height)',
  'term.dock(term.DockSide.Bottom)',
  'gfx.palette(["ff0000", "00ff00"])',
  'view = gfx.Canvas.create(20, 20, 2, 2, 4)',
  'view.frame([1, 1, 1, 1])',
  'view.show',
  'textSize = term.text_size',
  'print("text size " + textSize.width + "x" + textSize.height)',
  'print("replace me")',
  'term.replace_line(0, "replaced")'
].join('\n');

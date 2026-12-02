export const TERMINAL_EXTENSION_PROGRAM = [
  '#import greybel from "greybel:util"',
  '#import gfx from "greybel:canvas"',
  '#import term from "greybel:terminal"',
  'print("available " + greybel.is_available)',
  'size = term.size',
  'print("size " + size.width + "x" + size.height)',
  'term.dock("bottom")',
  'gfx.palette(["ff0000", "00ff00"])',
  'gfx.canvas(7, 20, 20, 2, 2, 4)',
  'gfx.frame(7, [1, 1, 1, 1])',
  'gfx.present(7)',
  'textSize = term.text_size',
  'print("text size " + textSize.width + "x" + textSize.height)',
  'print("replace me")',
  'term.replace_line(0, "replaced")'
].join('\n');

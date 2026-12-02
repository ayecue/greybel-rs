import { describe, expect, it } from 'vitest';

import { EditorPage } from './support/editor-page.js';
import { TERMINAL_EXTENSION_PROGRAM } from './support/terminal-extension.js';

describe('the terminal extension', () => {
  it('should report availability and size, draw canvas placements and replace text', async () => {
    const editor = await EditorPage.open(TERMINAL_EXTENSION_PROGRAM);
    const { page } = editor;
    const canvas = page.locator('.terminals canvas.terminal');
    const size = await canvas.evaluate((element) => ({ width: element.clientWidth, height: element.clientHeight }));

    await page.locator('button.run').click();
    await expect.poll(() => editor.getTerminalText()).toContain('replaced');
    await expect.poll(() => page.locator('button.run').isEnabled()).toBe(true);

    const text = await editor.getTerminalText();

    expect(text).toContain('available 1');
    expect(text).toContain(`size ${size.width}x${size.height}`);
    expect(text).toContain(`text size ${size.width}x${size.height - 28}`);
    expect(text).not.toContain('replace me');
    expect(text).not.toContain('\x1b]gb;');

    await expect
      .poll(async () => {
        const shot = (await canvas.screenshot()).toString('base64');

        return page.evaluate(
          async ({ image, y }) => {
            const element = document.createElement('img');

            element.src = `data:image/png;base64,${image}`;
            await element.decode();

            const context = new OffscreenCanvas(element.width, element.height).getContext('2d')!;

            context.drawImage(element, 0, 0);

            return Array.from(context.getImageData(20, y, 1, 1).data);
          },
          { image: shot, y: size.height - 8 }
        );
      })
      .toEqual([0, 255, 0, 255]);
  });
});

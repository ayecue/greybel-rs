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

  it('should collapse the run panel canvas without changing the program terminal size', async () => {
    const editor = await EditorPage.open(TERMINAL_EXTENSION_PROGRAM);
    const { page } = editor;
    const canvas = page.locator('.terminals canvas.terminal');
    const bar = page.locator('.terminals .canvas-collapse');

    expect(await bar.count()).toBe(0);
    await page.locator('button.run').click();
    await expect.poll(() => editor.getTerminalText()).toContain('replaced');
    await expect.poll(() => page.locator('button.run').isEnabled()).toBe(true);
    await expect.poll(() => bar.count()).toBe(1);

    const text = await editor.getTerminalText();
    const canvasBox = await canvas.boundingBox();
    const barBox = await bar.boundingBox();
    const size = await canvas.evaluate((element) => ({ width: element.clientWidth, height: element.clientHeight }));
    const toggle = bar.locator('button');

    expect(canvasBox).not.toBeNull();
    expect(barBox?.y).toBe(canvasBox!.y + canvasBox!.height - 44);
    expect(await toggle.getAttribute('aria-expanded')).toBe('true');
    expect(await toggle.getAttribute('title')).toBe('Collapse canvas');
    await toggle.click();
    await expect.poll(() => toggle.getAttribute('aria-expanded')).toBe('false');
    expect(await toggle.getAttribute('title')).toBe('Expand canvas');
    expect((await bar.boundingBox())?.y).toBe(canvasBox!.y + canvasBox!.height - 16);
    expect(await canvas.evaluate((element) => ({ width: element.clientWidth, height: element.clientHeight }))).toEqual(
      size
    );
    expect(await editor.getTerminalText()).toBe(text);
    await toggle.click();
    await expect.poll(() => toggle.getAttribute('aria-expanded')).toBe('true');
    expect((await bar.boundingBox())?.y).toBe(barBox?.y);
    expect(await editor.getTerminalText()).toBe(text);
  });
});

import { describe, expect, it } from 'vitest';

import { WIDTH, openPage, readRecordedCase, takeScreenshot } from './support/browser.js';
import { CANVAS_COMMANDS, CASE_INDICES, DOCK_AT_BOTTOM, MEAN, OVER_LIMIT } from './support/terminal.js';

describe('the terminal', () => {
  it.each(CASE_INDICES)('should draw recorded case %i the way Unity draws it', async (index) => {
    const record = readRecordedCase(index);
    const page = await openPage(WIDTH, record.height);

    await page.evaluate((source) => terminalPage.print(source), record.source);

    const shot = await takeScreenshot(page);
    const difference = await page.evaluate(({ shot, capture }) => terminalPage.compare(shot, capture), {
      shot,
      capture: record.capture
    });

    expect(difference.mean, JSON.stringify(difference)).toBeLessThan(MEAN);
    expect(difference.overLimit, JSON.stringify(difference)).toBeLessThan(OVER_LIMIT);
  });

  it('should draw a recorded case in software the way Unity draws it when the browser has no WebGL', async () => {
    const record = readRecordedCase(0);
    const page = await openPage(WIDTH, record.height, { webgl: false });

    expect(await page.evaluate(() => document.createElement('canvas').getContext('webgl2'))).toBeNull();
    await page.evaluate((source) => terminalPage.print(source), record.source);

    const shot = await takeScreenshot(page);
    const difference = await page.evaluate(({ shot, capture }) => terminalPage.compare(shot, capture), {
      shot,
      capture: record.capture
    });

    expect(difference.mean, JSON.stringify(difference)).toBeLessThan(MEAN);
    expect(difference.overLimit, JSON.stringify(difference)).toBeLessThan(OVER_LIMIT);
  });

  it.each([true, false])('should carry and draw canvas placements beside text (WebGL: %s)', async (webgl) => {
    const page = await openPage(20, 40, { webgl, pixelRatio: 2 });

    await page.evaluate((source) => terminalPage.drawOutput(source), CANVAS_COMMANDS);

    await expect
      .poll(() => page.evaluate(() => terminalPage.getCanvasDescription()))
      .toEqual({
        id: 7,
        version: 2,
        x: 3,
        y: 4,
        width: 2,
        height: 1,
        scale: 1.5,
        rgba: [255, 0, 0, 255, 0, 255, 0, 255]
      });
    await expect
      .poll(() => page.evaluate(() => terminalPage.getRegionDescription()))
      .toEqual({
        y: 0,
        width: 20,
        height: 5.5,
        textY: 5.5,
        textHeight: 34.5
      });

    if (webgl) {
      const shot = await takeScreenshot(page);

      expect(await page.evaluate((image) => terminalPage.readScreenshotPixel(image, 6, 8), shot)).toEqual([
        255, 0, 0, 255
      ]);
      expect(await page.evaluate((image) => terminalPage.readScreenshotPixel(image, 9, 8), shot)).toEqual([
        0, 255, 0, 255
      ]);
    } else {
      expect(await page.evaluate(() => terminalPage.readPixel(6, 8))).toEqual([255, 0, 0, 255]);
      expect(await page.evaluate(() => terminalPage.readPixel(9, 8))).toEqual([0, 255, 0, 255]);
    }

    await page.evaluate((source) => terminalPage.drawOutput(source), DOCK_AT_BOTTOM);
    await expect
      .poll(() => page.evaluate(() => terminalPage.getRegionDescription()))
      .toEqual({
        y: 34.5,
        width: 20,
        height: 5.5,
        textY: 0,
        textHeight: 34.5
      });

    if (webgl) {
      const shot = await takeScreenshot(page);

      expect(await page.evaluate((image) => terminalPage.readScreenshotPixel(image, 6, 77), shot)).toEqual([
        255, 0, 0, 255
      ]);
    } else {
      expect(await page.evaluate(() => terminalPage.readPixel(6, 77))).toEqual([255, 0, 0, 255]);
    }
  });

  it('should cut long lines by the line limits set', async () => {
    const page = await openPage(800, 400);
    const line = '<color=#ff0000>x</color>'.repeat(250);

    const getVertexBytes = () => page.evaluate(() => terminalPage.getVertexBytes());

    await page.evaluate((text) => terminalPage.print(text), line);

    const defaultVertexBytes = await getVertexBytes();

    await page.evaluate(() => terminalPage.setLineLimits({ textPerLine: 256 }));
    await expect.poll(getVertexBytes).toBeLessThan(defaultVertexBytes);
    await page.evaluate(() => terminalPage.setLineLimits(undefined));
    await expect.poll(getVertexBytes).toBe(defaultVertexBytes);
  });

  it('should scroll up with the wheel', async () => {
    const page = await openPage(400, 100);

    await page.evaluate(() => terminalPage.print(Array.from({ length: 40 }, (_, line) => `line ${line}`).join('\n')));

    const beforeScroll = await takeScreenshot(page);

    await page.mouse.move(200, 50);
    await page.evaluate(() => terminalPage.expectDraw());
    await page.mouse.wheel(0, -120);
    await page.evaluate(() => terminalPage.awaitDraw());
    expect(await takeScreenshot(page)).not.toBe(beforeScroll);
  });
});

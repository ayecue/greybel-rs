import type { Page } from 'playwright';
import { describe, expect, it } from 'vitest';

import { WIDTH, openPage, readRecordedCase, takeScreenshot } from './support/browser.js';
import {
  CANVAS_COMMANDS,
  CASE_INDICES,
  DOCK_AT_BOTTOM,
  LARGE_CANVAS_COMMANDS,
  MEAN,
  OVER_LIMIT,
  TINT_AND_SHOW
} from './support/terminal.js';

async function takeTerminalScreenshot(page: Page): Promise<string> {
  const bar = page.locator('.canvas-collapse');
  const visibility = await bar.evaluate((element) => element.style.visibility);

  await bar.evaluate((element) => (element.style.visibility = 'hidden'));

  const shot = await takeScreenshot(page);

  await bar.evaluate((element, value) => (element.style.visibility = value), visibility);

  return shot;
}

async function readTerminalPixel(page: Page, x: number, y: number): Promise<number[]> {
  const shot = await takeTerminalScreenshot(page);

  return page.evaluate(({ image, x, y }) => terminalPage.readScreenshotPixel(image, x, y), { image: shot, x, y });
}

async function readTerminalTextRows(page: Page): Promise<number[]> {
  const shot = await takeScreenshot(page);

  return page.evaluate((image) => terminalPage.readTextRows(image), shot);
}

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
    const page = await openPage(20, 60, { webgl, pixelRatio: 2 });

    await page.evaluate((source) => terminalPage.drawOutput(source), CANVAS_COMMANDS);

    await expect
      .poll(() => page.evaluate(() => terminalPage.getCanvasDescription()))
      .toEqual({
        id: 1,
        version: 1,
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
        textY: 21.5,
        textHeight: 38.5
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
        y: 54.5,
        width: 20,
        height: 5.5,
        textY: 0,
        textHeight: 38.5
      });

    if (webgl) {
      const shot = await takeScreenshot(page);

      expect(await page.evaluate((image) => terminalPage.readScreenshotPixel(image, 6, 117), shot)).toEqual([
        255, 0, 0, 255
      ]);
    } else {
      expect(await page.evaluate(() => terminalPage.readPixel(6, 117))).toEqual([255, 0, 0, 255]);
    }
  });

  it.each([true, false])('should collapse the canvas region and grow the text area (WebGL: %s)', async (webgl) => {
    const page = await openPage(100, 96, { webgl });
    const canvas = page.locator('#terminal');

    expect(await page.locator('.canvas-collapse').count()).toBe(0);
    await page.evaluate((source) => terminalPage.drawOutput(source), LARGE_CANVAS_COMMANDS);
    await page.evaluate(() => terminalPage.print('<color=#ffffff>first\nsecond</color>'));

    const bar = page.locator('.canvas-collapse');
    const toggle = bar.getByRole('button', { name: 'Collapse canvas' });

    expect(await bar.isVisible()).toBe(true);
    expect(await toggle.getAttribute('aria-expanded')).toBe('true');
    expect(await toggle.locator('.codicon-chevron-up').count()).toBe(1);
    expect((await bar.boundingBox())?.y).toBe(20);
    expect((await bar.boundingBox())?.height).toBe(16);
    await expect
      .poll(() => page.evaluate(() => terminalPage.getRegionDescription()))
      .toMatchObject({
        textY: 36,
        textHeight: 60
      });

    const size = await canvas.evaluate((element) => ({ width: element.clientWidth, height: element.clientHeight }));
    const textRows = await readTerminalTextRows(page);

    expect(await readTerminalPixel(page, 6, 8)).toEqual([255, 0, 0, 255]);
    await page.evaluate(() => terminalPage.expectDraw());
    await toggle.click();
    await page.evaluate(() => terminalPage.awaitDraw());

    const expandToggle = bar.getByRole('button', { name: 'Expand canvas' });

    expect(await expandToggle.getAttribute('aria-expanded')).toBe('false');
    expect(await expandToggle.locator('.codicon-chevron-down').count()).toBe(1);
    expect((await bar.boundingBox())?.y).toBe(0);
    expect(await canvas.evaluate((element) => ({ width: element.clientWidth, height: element.clientHeight }))).toEqual(
      size
    );
    expect(await readTerminalPixel(page, 6, 8)).toEqual([4, 8, 26, 255]);

    const collapseTextRows = await readTerminalTextRows(page);

    expect(collapseTextRows[0]).toBe(textRows[0]! - 20);
    await expect
      .poll(() => page.evaluate(() => terminalPage.getRegionDescription()))
      .toMatchObject({
        textY: 36,
        textHeight: 60
      });

    await page.evaluate(() => terminalPage.expectDraw());
    await expandToggle.click();
    await page.evaluate(() => terminalPage.awaitDraw());
    expect(await bar.getByRole('button', { name: 'Collapse canvas' }).getAttribute('aria-expanded')).toBe('true');
    expect(await readTerminalPixel(page, 6, 8)).toEqual([255, 0, 0, 255]);

    await page.evaluate((source) => terminalPage.drawOutput(source), DOCK_AT_BOTTOM);

    const bottomBar = page.locator('.canvas-collapse');

    expect((await bottomBar.boundingBox())?.y).toBe(60);
    expect(await bottomBar.locator('.codicon-chevron-down').count()).toBe(1);
    await page.evaluate(() => terminalPage.expectDraw());
    await bottomBar.getByRole('button', { name: 'Collapse canvas' }).click();
    await page.evaluate(() => terminalPage.awaitDraw());
    expect((await bottomBar.boundingBox())?.y).toBe(80);
    expect(await bottomBar.locator('.codicon-chevron-up').count()).toBe(1);
    expect(await readTerminalPixel(page, 6, 80)).toEqual([4, 8, 26, 255]);
  });

  it('should mark new frames during collapse and show the latest frame on expand', async () => {
    const page = await openPage(20, 60);

    await page.evaluate((source) => terminalPage.drawOutput(source), CANVAS_COMMANDS);

    const bar = page.locator('.canvas-collapse');
    const dot = bar.locator('.canvas-update-dot');
    const initialShot = await takeTerminalScreenshot(page);

    await bar.getByRole('button', { name: 'Collapse canvas' }).click();
    expect(await dot.isVisible()).toBe(false);
    await page.evaluate(() => terminalPage.redraw());
    expect(await dot.isVisible()).toBe(false);
    await page.evaluate((source) => terminalPage.drawOutput(source), TINT_AND_SHOW);
    expect(await dot.isVisible()).toBe(true);
    expect(await dot.evaluate((element) => getComputedStyle(element).backgroundColor)).toBe('rgb(255, 0, 0)');
    await expect.poll(() => page.evaluate(() => terminalPage.getCanvasDescription())).toMatchObject({ version: 2 });
    await page.evaluate(() => terminalPage.expectDraw());
    await bar.getByRole('button', { name: 'Expand canvas' }).click();
    await page.evaluate(() => terminalPage.awaitDraw());
    expect(await dot.isVisible()).toBe(false);
    await expect.poll(() => page.evaluate(() => terminalPage.getCanvasDescription())).toMatchObject({ version: 2 });
    expect(await takeTerminalScreenshot(page)).toBe(initialShot);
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

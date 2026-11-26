import { describe, expect, it } from 'vitest';

import { WIDTH, openPage, readRecordedCase, takeScreenshot } from './support/browser.js';
import { CASE_INDICES, MEAN, OVER_LIMIT } from './support/terminal.js';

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

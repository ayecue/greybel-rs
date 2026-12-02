import * as assert from 'assert';
import * as vscode from 'vscode';

import type { FeatureContainer } from '../../src/feature-container';
import type { FrameDescription } from '../../src/preview/editor.generated';
import { DebugRecorder } from './support/debug';
import { extensionUnderTest } from './support/webview';
import { TIMEOUT, fixture } from './support/workspace';

describe('the preview terminal extension', function () {
  this.timeout(TIMEOUT);

  before(async () => {
    await vscode.workspace
      .getConfiguration('greybel')
      .update('interpreter.useDefaultArgs', true, vscode.ConfigurationTarget.Workspace);
  });

  after(async () => {
    await vscode.workspace
      .getConfiguration('greybel')
      .update('interpreter.useDefaultArgs', undefined, vscode.ConfigurationTarget.Workspace);
  });

  it('should report availability and size, carry canvas placements and replace text', async () => {
    const features = (await extensionUnderTest().activate()) as FeatureContainer;

    await vscode.commands.executeCommand('greybel.preview');

    let size: ReturnType<FeatureContainer['preview']['getTerminalSize']> = undefined;

    for (let attempt = 0; attempt < 100; attempt++) {
      size = features.preview.getTerminalSize();
      if (size !== undefined) break;
      await new Promise((resolve) => setTimeout(resolve, 50));
    }

    assert.ok(size, 'the preview reported its text area size');

    const recorder = new DebugRecorder();

    try {
      await recorder.start(fixture('terminal-extension.src'), false);
      await recorder.terminated();
    } finally {
      recorder.dispose();
    }

    const job = features.jobs.records[0]!;
    const source = features.preview.sources.find((candidate) => candidate.id === job.outputSource);

    assert.ok(source);

    let frame: FrameDescription | undefined;

    for (let attempt = 0; attempt < 400; attempt++) {
      frame = await features.preview.readFrame();
      if (frame.placements.length > 0) break;
      await new Promise((resolve) => setTimeout(resolve, 50));
    }

    assert.ok(frame);

    const text = frame.text;

    assert.ok(text.includes('available 1'), text);

    const sizeMatch = /(?:^|\n)size (\d+)x(\d+)(?:\n|$)/.exec(text);

    assert.ok(sizeMatch, text);

    const launchSize = { width: Number(sizeMatch[1]), height: Number(sizeMatch[2]) };

    assert.ok(text.includes(`text size ${launchSize.width}x${launchSize.height - 28}`), text);
    assert.ok(text.includes('replaced'), text);
    assert.ok(!text.includes('replace me'), text);
    assert.ok(!text.includes('\x1b]gb;'), text);
    assert.strictEqual(frame.placements.length, 1, text);
    assert.ok(frame.meshCount > 0, text);

    const viewSize = features.preview.getTerminalSize();

    assert.ok(viewSize);

    const { region } = frame;

    assert.ok(region);
    assert.deepStrictEqual(
      { y: region.y, width: region.width, height: region.height, textY: region.textY, textHeight: region.textHeight },
      {
        y: 0,
        width: viewSize.width,
        height: 28,
        textY: 28,
        textHeight: viewSize.height - 28
      }
    );

    const placement = frame.placements[0]!;

    assert.deepStrictEqual(
      {
        id: placement.id,
        version: placement.version,
        x: placement.x,
        y: placement.y,
        width: placement.width,
        height: placement.height,
        scale: placement.scale,
        rgba: Array.from(placement.rgba)
      },
      {
        id: 7,
        version: 2n,
        x: 20,
        y: 20,
        width: 2,
        height: 2,
        scale: 4,
        rgba: Array.from({ length: 4 }, () => [0, 255, 0, 255]).flat()
      }
    );
  });
});

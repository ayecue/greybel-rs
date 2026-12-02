import * as assert from 'assert';
import { Key, Output, OutputBatch } from 'greybel-io-web';
import { Exit } from 'greybel-runtime';

import commands from '../../../../../greybel/rs/greybel-terminal-extension/fixtures/commands.json';
import { RecordedTerminal } from './support/terminal';
import { TIMEOUT, fixture } from './support/workspace';

function batchLine(name: string): string {
  const batch = commands.batches.find((candidate) => candidate.name === name);

  assert.ok(batch, name);

  return batch.line;
}

const MISSING_CANVAS_ERROR = 'terminal extension: command 0 (present): there is no canvas 3';

describe("the program's terminal", function () {
  this.timeout(TIMEOUT);

  let terminal: RecordedTerminal;

  beforeEach(async () => {
    terminal = await RecordedTerminal.start();
  });

  afterEach(() => {
    terminal.dispose();
  });

  it('should show rich text as the runtime renders it, in the order it was printed', async () => {
    terminal.page.handleOutputBatch(
      new OutputBatch({
        entries: [
          new Output.Print({ text: '<color=#FF0000>red</color>', newLine: true, replace: false }),
          new Output.Print({ text: '<b>bold</b>', newLine: true, replace: false })
        ]
      })
    );
    terminal.page.printError('failure');

    await terminal.sent('failure');
    assert.strictEqual(
      terminal.written.join(''),
      '\x1b[38;2;255;0;0mred\x1b[0m\r\n\x1b[1mbold\x1b[0m\r\n\x1b[31mfailure\x1b[0m\r\n'
    );
  });

  it('should execute terminal extension commands without writing their lines as text', async () => {
    terminal.page.handleOutputBatch(
      new OutputBatch({ entries: [new Output.Print({ text: 'one\ntwo', newLine: true, replace: false })] })
    );
    terminal.page.handleOutputBatch(
      new OutputBatch({
        entries: [
          new Output.Print({
            text: `${batchLine('an empty canvas')}\n${batchLine('replace the last line with done')}`,
            newLine: true,
            replace: false
          })
        ]
      })
    );

    await terminal.sent('done');

    const output = terminal.written.join('');

    assert.ok(!output.includes('\x1b]gb;'), JSON.stringify(output));
    assert.ok(output.endsWith('one\r\ndone\r\n'), JSON.stringify(output));
  });

  it('should show a failing terminal extension command as its error line, once', async () => {
    terminal.page.handleOutputBatch(
      new OutputBatch({
        entries: [
          new Output.Print({
            text: `before\n${batchLine('present the missing canvas 3')}\nafter`,
            newLine: true,
            replace: false
          })
        ]
      })
    );

    await terminal.sent('after');

    const output = terminal.written.join('');

    assert.ok(!output.includes('\x1b]gb;'), JSON.stringify(output));
    assert.strictEqual(output.split(MISSING_CANVAS_ERROR).length, 2, JSON.stringify(output));
    assert.ok(output.endsWith(`before\r\n${MISSING_CANVAS_ERROR}\r\nafter\r\n`), JSON.stringify(output));
  });

  it('should poll the latest key typed into the terminal since the previous poll, without a queue', async () => {
    assert.strictEqual(terminal.page.handlePollKey().key, undefined);

    await terminal.type('abc');

    assert.deepStrictEqual(terminal.page.handlePollKey().key, new Key.Char({ value: 'c' }));
    assert.strictEqual(terminal.page.handlePollKey().key, undefined);
  });

  it('should poll an arrow key typed several times between polls as that arrow key', async () => {
    terminal.page.handlePollKey();

    await terminal.type('\x1b[A\x1b[A\x1b[A');

    assert.deepStrictEqual(terminal.page.handlePollKey().key, new Key.Up());
  });

  it("should give a running program's poll_input the latest key typed into VS Code's terminal", async () => {
    const exit = terminal.run(fixture('keys/poll.src'));

    await terminal.sent('polling');
    await terminal.type('abc');
    await terminal.sent('key 1: c');
    await terminal.type('\x1b[A\x1b[A');
    await terminal.sent('key 2: UpArrow');

    assert.ok((await exit) instanceof Exit.Completion, String(await exit));
  });
});

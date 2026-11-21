import { ChannelError } from 'duplex-core';
import {
  Key,
  KeyPoll,
  KeyPollResult,
  Output,
  PageRouter,
  ReadFailure,
  type OutputBatch,
  type ReadKey,
  type ReadLine
} from 'greybel-io-web';
import { LineLimits, Render, RichText, type TerminalChannel } from 'greyhack-terminal-text';
import { type Disposable, EventEmitter } from 'vscode';

import PseudoTerminal from '../debug/pseudo-terminal';
import type { PreviewOutput } from '../preview/source-list';
import type { TerminalLineLimits } from '../project';
import { toKey, toKeys } from './terminal-keys';

export class TerminalPage extends PageRouter {
  readonly terminal: PseudoTerminal;
  readonly #channel: TerminalChannel;
  readonly #preview: PreviewOutput;
  readonly #endEvent = new EventEmitter<void>();

  #printQueue: Promise<void> = Promise.resolve();
  #isOver = false;
  #lineLimits: LineLimits | undefined;
  #isReading = false;
  /**
   * Key presses typed while no read is pending, from the program's first `poll_input` on. The terminal reports no
   * key-ups, so each typed key counts as a press; a key that stays down repeats through the keyboard's auto-repeat.
   */
  #keyPoll: KeyPoll | undefined;
  #keyListener: Disposable | undefined;

  constructor(channel: TerminalChannel, preview: PreviewOutput) {
    super();
    PseudoTerminal.activeTerminal?.dispose();
    this.terminal = new PseudoTerminal('greybel');
    this.#channel = channel;
    this.#preview = preview;
    this.terminal.focus();
  }

  override onOutputBatch(message: OutputBatch): void {
    this.#preview.show(message.entries);
    this.#show(message.entries);
  }

  override async onReadLine(message: ReadLine): Promise<string> {
    await this.#showPrompt(message.prompt);

    this.#isReading = true;

    const line = await this.terminal.waitForInput(this.#endEvent.event, message.prompt, message.echo);

    this.#isReading = false;

    if (this.#isOver) throw ChannelError.fail(ReadFailure.Cancellation);

    return line;
  }

  override async onReadKey(message: ReadKey): Promise<Key> {
    await this.#showPrompt(message.prompt);

    this.#isReading = true;

    const input = await this.terminal.waitForKeyPress(this.#endEvent.event);

    this.#isReading = false;

    if (this.#isOver || input === '') throw ChannelError.fail(ReadFailure.Cancellation);

    return toKey(input);
  }

  override onPollKey(): KeyPollResult {
    if (this.#keyPoll === undefined) {
      const keyPoll = new KeyPoll();

      this.#keyPoll = keyPoll;
      this.#keyListener = this.terminal.onInput((input) => {
        if (this.#isReading) return;
        for (const key of toKeys(input)) keyPoll.press(key);
      });
      this.terminal.focus();
    }

    return new KeyPollResult({ key: this.#keyPoll.poll() });
  }

  /** `undefined` splits long lines as the game does. */
  setLineLimits(limits: TerminalLineLimits | undefined): void {
    this.#lineLimits = limits === undefined ? undefined : new LineLimits(limits);
  }

  printError(text: string): void {
    this.#printQueue = this.#printQueue.then(() => this.terminal.print(`\x1b[31m${text}\x1b[0m`));
  }

  end(): void {
    this.#keyListener?.dispose();
    this.#isOver = true;
    this.#endEvent.fire();
  }

  #showPrompt(prompt: string): Promise<void> {
    const entry = new Output.Print({ text: prompt, newLine: false, replace: false });

    this.#preview.show([entry]);

    return this.#show([entry]);
  }

  #show(entries: Output[]): Promise<void> {
    const prints = entries.filter((entry) => entry instanceof Output.Print);

    const columns = this.terminal.dimensions?.columns ?? 0;
    const ansiTexts = this.#render(
      prints.map(
        (print) =>
          new RichText({ text: print.text, columns: print.newLine ? columns : 0, lineLimits: this.#lineLimits })
      )
    );

    this.#printQueue = this.#printQueue.then(async () => {
      const texts = await ansiTexts;
      let index = 0;

      for (const entry of entries) {
        if (entry instanceof Output.Clear) {
          this.terminal.clear();
        } else if (entry instanceof Output.Print) {
          const text = texts[index++]!;

          if (entry.replace) this.terminal.replaceLastLine(text);
          else this.terminal.print(text, entry.newLine);
        }
      }
    });

    return this.#printQueue;
  }

  async #render(texts: RichText[]): Promise<string[]> {
    if (texts.length === 0) return [];
    try {
      return (await this.#channel.send(new Render({ texts }))).texts;
    } catch {
      return texts.map(({ text }) => text);
    }
  }
}

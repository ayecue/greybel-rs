import { PageRouter } from '../page.generated.js';
import { Key, KeyPollResult } from '../protocol.generated.js';
import { KeyMap } from './key-map.js';
import { KeyPoll } from './key-poll.js';

export class KeyboardInput extends PageRouter {
  readonly #target: EventTarget;
  /** Created by the first poll. */
  #keyPoll: KeyPoll | undefined;
  #isReading = false;

  readonly #onPollKeyDown = (event: Event) => {
    const keyEvent = event as KeyboardEvent;

    if (this.#isReading || !KeyPoll.accepts(keyEvent)) return;
    event.preventDefault();
    this.#keyPoll?.keyDown(keyEvent);
  };

  readonly #onPollKeyUp = (event: Event) => {
    this.#keyPoll?.keyUp(event as KeyboardEvent);
  };

  constructor(target: EventTarget) {
    super();
    this.#target = target;
  }

  override onReadKey(): Promise<Key> {
    return this.#readUntil((key) => key);
  }

  override onReadLine(): Promise<string> {
    let line: string[] = [];

    return this.#readUntil((key) => {
      if (key instanceof Key.Enter) return line.join('');
      if (key instanceof Key.Char) line.push(key.value);
      if (key instanceof Key.Backspace) line = line.slice(0, -1);

      return undefined;
    });
  }

  /** Tracks key presses from the first poll on; see `KeyPoll`. */
  override onPollKey(): KeyPollResult {
    if (this.#keyPoll === undefined) {
      this.#keyPoll = new KeyPoll();
      this.#target.addEventListener('keydown', this.#onPollKeyDown);
      this.#target.addEventListener('keyup', this.#onPollKeyUp);
    }

    return new KeyPollResult({ key: this.#keyPoll.poll() });
  }

  #readUntil<T>(until: (key: Key) => T | undefined): Promise<T> {
    this.#isReading = true;

    return new Promise((resolve) => {
      const listener = (event: Event) => {
        const key = KeyMap.of(event as KeyboardEvent);

        if (key === undefined) return;
        event.preventDefault();

        const value = until(key);

        if (value === undefined) return;
        this.#target.removeEventListener('keydown', listener);
        this.#isReading = false;
        resolve(value);
      };

      this.#target.addEventListener('keydown', listener);
    });
  }
}

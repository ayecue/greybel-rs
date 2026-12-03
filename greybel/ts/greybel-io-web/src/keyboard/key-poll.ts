import { Key, KeyPollResult } from '../protocol.generated.js';
import { KeyMap } from './key-map.js';

/**
 * A poll returns the latest press, else the current key; presses between polls are not queued. With key-up events
 * the poll result also lists every press since the previous poll and every key down, for terminal-extension key
 * capture, where several keys can be down.
 */
export class KeyPoll {
  #downKey: { readonly code: string; readonly key: Key } | undefined;
  #latestPress: Key | undefined;
  #presses: Key[] = [];
  /** Oldest press first. */
  #downKeys: { readonly code: string; readonly key: Key }[] = [];

  static accepts(event: KeyboardEvent): boolean {
    const key = KeyMap.findKey(event);

    if (key === undefined || event.ctrlKey || event.altKey || event.metaKey) return false;

    return !(key instanceof Key.Shift || key instanceof Key.Control || key instanceof Key.Alt);
  }

  /** Auto-repeats change nothing. */
  recordKeyDown(event: KeyboardEvent): void {
    const key = KeyMap.findKey(event);

    if (key === undefined || event.repeat) return;
    this.#downKey = { code: event.code, key };
    this.#latestPress = key;
    this.#presses.push(key);
    if (this.#downKeys.some((down) => down.code === event.code)) return;
    this.#downKeys.push({ code: event.code, key });
  }

  recordKeyUp(event: KeyboardEvent): void {
    this.#downKeys = this.#downKeys.filter((down) => down.code !== event.code);
    if (this.#downKey?.code !== event.code) return;
    this.#downKey = undefined;
  }

  /** For terminals without key-up events. */
  press(key: Key): void {
    this.#latestPress = key;
  }

  /** As the game does when the terminal loses focus. */
  release(): void {
    this.#downKey = undefined;
    this.#downKeys = [];
  }

  clear(): void {
    this.#downKey = undefined;
    this.#latestPress = undefined;
    this.#presses = [];
    this.#downKeys = [];
  }

  poll(): Key | undefined {
    const key = this.#latestPress ?? this.#downKey?.key;

    this.#latestPress = undefined;

    return key;
  }

  /** A poll for a page with key-up events: `poll`'s key, the presses since the previous poll and the keys down. */
  createResult(): KeyPollResult {
    const presses = this.#presses;

    this.#presses = [];

    return new KeyPollResult({
      key: this.poll(),
      presses,
      pressedKeys: this.#downKeys.map((down) => down.key)
    });
  }
}

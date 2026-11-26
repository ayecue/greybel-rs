import { Key } from '../protocol.generated.js';
import { KeyMap } from './key-map.js';

/** A poll returns the latest press, else the current key; presses between polls are not queued. */
export class KeyPoll {
  #downKey: { readonly code: string; readonly key: Key } | undefined;
  #latestPress: Key | undefined;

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
  }

  recordKeyUp(event: KeyboardEvent): void {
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
  }

  clear(): void {
    this.#downKey = undefined;
    this.#latestPress = undefined;
  }

  poll(): Key | undefined {
    const key = this.#latestPress ?? this.#downKey?.key;

    this.#latestPress = undefined;

    return key;
  }
}

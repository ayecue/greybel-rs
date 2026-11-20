import { Key } from '../protocol.generated.js';
import { KeyMap } from './key-map.js';

/**
 * Key state for `poll_input` as Grey Hack's terminal tracks it (`Terminal.UpdatePollInput`,
 * `AppLauncher.SetPendingInput`): the key that is down and the key pressed since the previous poll. A poll returns the
 * latest press, else the key still down, so a key that stays down repeats on every poll and presses between polls
 * don't stack up.
 */
export class KeyPoll {
  #downKey: { readonly code: string; readonly key: Key } | undefined;
  #latestPress: Key | undefined;

  /** Whether `event` is a key `poll_input` reports: no modifier key and no Ctrl, Alt or Cmd combination. */
  static accepts(event: KeyboardEvent): boolean {
    const key = KeyMap.of(event);

    if (key === undefined || event.ctrlKey || event.altKey || event.metaKey) return false;

    return !(key instanceof Key.Shift || key instanceof Key.Control || key instanceof Key.Alt);
  }

  /** Records the key of `event` as pressed and down until its key-up; auto-repeats change nothing. */
  keyDown(event: KeyboardEvent): void {
    const key = KeyMap.of(event);

    if (key === undefined || event.repeat) return;
    this.#downKey = { code: event.code, key };
    this.#latestPress = key;
  }

  keyUp(event: KeyboardEvent): void {
    if (this.#downKey?.code !== event.code) return;
    this.#downKey = undefined;
  }

  /** Records `key` as pressed, for terminals without key-up events. */
  press(key: Key): void {
    this.#latestPress = key;
  }

  /** Releases the key that is down, as the game does when the terminal loses focus. */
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

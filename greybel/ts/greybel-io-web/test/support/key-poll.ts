/** A keyboard event of `key` at `code` with no modifier, unless `options` sets one. */
export function keyEvent(key: string, code: string, options: Partial<KeyboardEvent> = {}): KeyboardEvent {
  return { key, code, repeat: false, ctrlKey: false, altKey: false, metaKey: false, ...options } as KeyboardEvent;
}

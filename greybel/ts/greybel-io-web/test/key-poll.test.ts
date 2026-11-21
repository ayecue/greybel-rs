import { describe, expect, it } from 'vitest';

import { Key, KeyPoll } from '../src/index.js';
import { keyEvent } from './support/key-poll.js';

describe('KeyPoll', () => {
  it('should return the last key pressed since the previous poll and none stacked up', () => {
    const keyPoll = new KeyPoll();

    keyPoll.press(new Key.Char({ value: 'w' }));
    keyPoll.press(new Key.Char({ value: 'a' }));

    expect([keyPoll.poll(), keyPoll.poll()]).toStrictEqual([new Key.Char({ value: 'a' }), undefined]);
  });

  it('should return a key that is down on every poll until its key-up', () => {
    const keyPoll = new KeyPoll();
    const down = keyEvent('d', 'KeyD');

    keyPoll.keyDown(down);
    keyPoll.keyDown({ ...down, repeat: true });

    const repeatPolls = [keyPoll.poll(), keyPoll.poll()];

    keyPoll.keyUp(keyEvent('d', 'KeyD'));

    expect([...repeatPolls, keyPoll.poll()]).toStrictEqual([
      new Key.Char({ value: 'd' }),
      new Key.Char({ value: 'd' }),
      undefined
    ]);
  });

  it('should return a key tapped between two polls once', () => {
    const keyPoll = new KeyPoll();

    keyPoll.keyDown(keyEvent('ArrowUp', 'ArrowUp'));
    keyPoll.keyUp(keyEvent('ArrowUp', 'ArrowUp'));

    expect([keyPoll.poll(), keyPoll.poll()]).toStrictEqual([new Key.Up(), undefined]);
  });

  it('should accept no modifier key and no Ctrl, Alt or Cmd combination', () => {
    const accepted = [
      keyEvent('Shift', 'ShiftLeft'),
      keyEvent('c', 'KeyC', { ctrlKey: true }),
      keyEvent('x', 'KeyX', { metaKey: true }),
      keyEvent('A', 'KeyA', { shiftKey: true })
    ].map((event) => KeyPoll.accepts(event));

    expect(accepted).toStrictEqual([false, false, false, true]);
  });
});

import { describe, expect, it } from 'vitest';

import { Key, KeyPoll } from '../src/index.js';
import { createKeyEvent } from './support/key-poll.js';

describe('KeyPoll', () => {
  it('should return the last key pressed since the previous poll and none stacked up', () => {
    const keyPoll = new KeyPoll();

    keyPoll.press(new Key.Char({ value: 'w' }));
    keyPoll.press(new Key.Char({ value: 'a' }));

    expect([keyPoll.poll(), keyPoll.poll()]).toStrictEqual([new Key.Char({ value: 'a' }), undefined]);
  });

  it('should return a key that is down on every poll until its key-up', () => {
    const keyPoll = new KeyPoll();
    const down = createKeyEvent('d', 'KeyD');

    keyPoll.recordKeyDown(down);
    keyPoll.recordKeyDown({ ...down, repeat: true });

    const repeatPolls = [keyPoll.poll(), keyPoll.poll()];

    keyPoll.recordKeyUp(createKeyEvent('d', 'KeyD'));

    expect([...repeatPolls, keyPoll.poll()]).toStrictEqual([
      new Key.Char({ value: 'd' }),
      new Key.Char({ value: 'd' }),
      undefined
    ]);
  });

  it('should return a key tapped between two polls once', () => {
    const keyPoll = new KeyPoll();

    keyPoll.recordKeyDown(createKeyEvent('ArrowUp', 'ArrowUp'));
    keyPoll.recordKeyUp(createKeyEvent('ArrowUp', 'ArrowUp'));

    expect([keyPoll.poll(), keyPoll.poll()]).toStrictEqual([new Key.Up(), undefined]);
  });

  it('should accept no modifier key and no Ctrl, Alt or Cmd combination', () => {
    const acceptances = [
      createKeyEvent('Shift', 'ShiftLeft'),
      createKeyEvent('c', 'KeyC', { ctrlKey: true }),
      createKeyEvent('x', 'KeyX', { metaKey: true }),
      createKeyEvent('A', 'KeyA', { shiftKey: true })
    ].map((event) => KeyPoll.accepts(event));

    expect(acceptances).toStrictEqual([false, false, false, true]);
  });
});

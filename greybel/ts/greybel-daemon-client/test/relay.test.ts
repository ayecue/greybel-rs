import { describe, expect, it } from 'vitest';

import { Daemon, channelIdOf } from '../src/index.js';

describe('the relay of a protocol', () => {
  it('should name the channel id duplex gives the protocol', () => {
    expect(channelIdOf(Daemon.channel)).toBe(Daemon.channelId);
    expect(channelIdOf('greybel-builder')).toBe(2914167647);
  });
});

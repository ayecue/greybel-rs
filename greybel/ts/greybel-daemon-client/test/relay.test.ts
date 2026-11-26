import { describe, expect, it } from 'vitest';

import { Daemon, computeChannelId } from '../src/index.js';

describe('the relay of a protocol', () => {
  it('should name the channel id duplex gives the protocol', () => {
    expect(computeChannelId(Daemon.channel)).toBe(Daemon.channelId);
    expect(computeChannelId('greybel-builder')).toBe(2914167647);
  });
});

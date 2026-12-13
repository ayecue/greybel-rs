import { ChannelRole, RelayChannel } from './daemon.client.generated.js';

export function createRelay(name: string, programRole: ChannelRole): RelayChannel {
  return new RelayChannel({ channel: computeChannelId(name), programRole });
}

/** FNV-1a, as duplex computes it. */
export function computeChannelId(name: string): number {
  let hash = 0x811c9dc5;

  for (const byte of new TextEncoder().encode(name)) {
    hash = Math.imul(hash ^ byte, 0x01000193) >>> 0;
  }

  return hash;
}

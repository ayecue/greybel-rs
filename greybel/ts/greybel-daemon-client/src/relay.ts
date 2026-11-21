import { ChannelRole, RelayChannel } from './client.generated.js';

/** The relay of the protocol named `name`, such as `greybel-runtime`, in which the task's program has `programRole`. */
export function relayOf(name: string, programRole: ChannelRole): RelayChannel {
  return new RelayChannel({ channel: channelIdOf(name), programRole });
}

/** The channel id of the protocol named `name`: its FNV-1a hash, as duplex computes it. */
export function channelIdOf(name: string): number {
  let hash = 0x811c9dc5;

  for (const byte of new TextEncoder().encode(name)) {
    hash = Math.imul(hash ^ byte, 0x01000193) >>> 0;
  }

  return hash;
}

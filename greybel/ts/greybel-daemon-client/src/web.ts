// The browser-safe part of the package: the protocol, connections over any transport, and the host of a daemon worker.
export * from './client.generated.js';
export { channelIdOf, relayOf } from './relay.js';
export { DaemonFailure, DaemonSession } from './session.js';
export { type ProgramWorkerFactory, WebDaemon } from './web-daemon.js';

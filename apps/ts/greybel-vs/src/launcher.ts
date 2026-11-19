import type { Transport } from 'duplex-core';
import type { Disposable } from 'vscode';

import type { ProjectServer } from './project';

export interface Peer {
  readonly transport: Transport;
  stop(): void;
}

export interface Launcher {
  launch(): Peer;
}

/** Starts a runtime connected to the window game server's `seed` world for mock programs, or directly to Grey Hack when `seed` is absent. */
export interface RuntimeLauncher {
  launch(seed: string | undefined): Promise<Peer>;
}

/** Window game server shared by all runtime programs; `C` is the runtime connection type. */
export interface WorldHost<C> extends Disposable {
  connect(seed: string): Promise<C>;
  /** Regenerates the world, interrupting programs running in it. */
  reset(): Promise<void>;
  /** Stops the world resources started by this window. */
  dispose(): void;
}

/** A language server the extension starts once; disposing it stops the server. */
export interface LanguageServerHost extends Disposable {
  start(): Promise<ProjectServer>;
}

export interface ProgramSuite extends Disposable {
  readonly languageServer: LanguageServerHost;
  readonly builder: Launcher;
  readonly runtime: RuntimeLauncher;
  readonly world: WorldHost<unknown>;
}

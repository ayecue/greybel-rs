import type { Transport } from 'duplex-core';
import type { Disposable } from 'vscode';

import type { ProjectServer } from '../project';

export interface Peer {
  readonly transport: Transport;
  stop(): void;
}

export interface Launcher {
  launch(): Peer | Promise<Peer>;
}

/** Starts a runtime connected to the window game server's `seed` world for mock programs, or directly to Grey Hack when `seed` is absent. */
export interface RuntimeLauncher {
  launch(seed: string | undefined): Promise<Peer>;
}

/**
 * The world the window's programs last connected to: the world server of this machine's daemon on `port`, or a world
 * in the window's memory, which isn't saved.
 */
export type WorldDescription =
  | { readonly kind: 'shared'; readonly seed: string; readonly port: number }
  | { readonly kind: 'memory'; readonly seed: string };

/** The worlds of the window's runtime programs. */
export interface WorldHost extends Disposable {
  /** The world of the last connection, or undefined before the first. */
  describe(): WorldDescription | undefined;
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
  readonly world: WorldHost;
}

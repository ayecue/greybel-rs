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

export interface RuntimeLauncher {
  launch(seed: string | undefined): Promise<Peer>;
}

export type WorldDescription =
  | { readonly kind: 'shared'; readonly seed: string; readonly port: number }
  | { readonly kind: 'memory'; readonly seed: string };

export interface WorldHost extends Disposable {
  describe(): WorldDescription | undefined;
  reset(): Promise<void>;
  dispose(): void;
}

export interface LanguageServerHost extends Disposable {
  start(): Promise<ProjectServer>;
}

export interface ProgramSuite extends Disposable {
  readonly languageServer: LanguageServerHost;
  readonly builder: Launcher;
  readonly runtime: RuntimeLauncher;
  readonly world: WorldHost;
}

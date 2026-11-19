import vscode, { Uri } from 'vscode';

import { LanguageServer } from '../language-client';
import type { ProgramSuite } from '../launcher';
import { Configuration } from '../settings';
import { ProcessLauncher } from './process';
import { RuntimePeerLauncher } from './runtime';
import { WorldProcess } from './world-process';

/**
 * The native programs of dist/bin: greybel-lsp, a greybel-builder per task, a greybel-runtime per debug session, and
 * the world server this machine's windows share.
 */
export class NativeProgramSuite implements ProgramSuite {
  readonly languageServer: LanguageServer;
  readonly builder: ProcessLauncher;
  readonly runtime: RuntimePeerLauncher<string>;
  readonly world: WorldProcess;

  constructor(extensionUri: Uri) {
    this.languageServer = new LanguageServer(extensionUri);
    this.builder = new ProcessLauncher(extensionUri, 'greybel-builder');
    this.world = new WorldProcess(
      new ProcessLauncher(extensionUri, 'greyhack-world-server').getBinaryPath(),
      new ProcessLauncher(extensionUri, 'greybel-runtime').getBinaryPath(),
      () => {
        const configuration = new Configuration();

        return {
          port: configuration.get('world.port'),
          idleTimeout: configuration.get('world.idleTimeout'),
          folder: configuration.get('world.folder')
        };
      },
      (reason) => void vscode.window.showWarningMessage(`The debug session uses a world of this window: ${reason}.`)
    );
    this.runtime = new RuntimePeerLauncher(this.world, (address) =>
      new ProcessLauncher(extensionUri, 'greybel-runtime', address === undefined ? [] : ['--world', address]).launch()
    );
  }

  dispose(): void {
    this.world.dispose();
    this.languageServer.dispose();
  }
}

import vscode from 'vscode';
import type { DaemonFailure } from 'greybel-daemon-client';

import { ToolchainVersion } from '../daemon/toolchain/version';
import { Feature } from '../feature';
import type { DaemonUpdate } from './daemon-update';

export class DaemonUpdatePrompt extends Feature {
  readonly #daemonUpdate: DaemonUpdate;
  readonly #isReloadRequired: boolean;
  #shouldPrompt = true;

  constructor(daemonUpdate: DaemonUpdate, isReloadRequired = false) {
    super();
    this.#daemonUpdate = daemonUpdate;
    this.#isReloadRequired = isReloadRequired;
  }

  show(failure: DaemonFailure): void {
    if (!failure.versionRefusal?.isProviderUpdate || !this.#shouldPrompt) return;

    this.#shouldPrompt = false;

    void vscode.window
      .showErrorMessage(`${failure.message} Update it, or set greybel.daemon.autoUpdate.`, 'Update the daemon')
      .then((choice) => {
        if (choice === undefined) return;

        void this.update();
      });
  }

  async update(): Promise<void> {
    try {
      await vscode.window.withProgress(
        { location: vscode.ProgressLocation.Notification, title: 'Greybel' },
        (progress) => this.#daemonUpdate.run(ToolchainVersion.VERSION, (message) => progress.report({ message }))
      );
    } catch (error) {
      this.#shouldPrompt = true;
      void vscode.window.showErrorMessage(
        `The Greybel daemon wasn't updated: ${error instanceof Error ? error.message : String(error)}`
      );

      return;
    }

    this.#shouldPrompt = true;

    const message = 'The Greybel daemon is updated.';

    if (!this.#isReloadRequired) {
      void vscode.window.showInformationMessage(message);

      return;
    }

    const reloadLabel = 'Reload window';

    if ((await vscode.window.showInformationMessage(message, reloadLabel)) !== reloadLabel) return;

    await vscode.commands.executeCommand('workbench.action.reloadWindow');
  }
}

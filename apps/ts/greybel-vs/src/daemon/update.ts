import vscode from 'vscode';
import { ChannelError } from 'duplex-core';
import { DaemonAccess, type DaemonFailure, DaemonHost, UpdateFailure } from 'greybel-daemon-client';

import { Feature } from '../feature';
import { Configuration } from '../settings/configuration';
import { ToolchainVersion } from './toolchain/version';

export class DaemonUpdate extends Feature {
  static readonly COMMAND = 'greybel.daemon.update';
  readonly #hasPendingReload: boolean;
  #hasUpdateOffer = false;

  /** With `hasPendingReload`, the window runs its WebAssembly programs until it reloads after an update. */
  constructor(hasPendingReload = false) {
    super();
    this.#hasPendingReload = hasPendingReload;
    this.register(vscode.commands.registerCommand(DaemonUpdate.COMMAND, () => this.update(false)));
  }

  offer(failure: DaemonFailure): void {
    if (!failure.versionRefusal?.isProviderUpdate || this.#hasUpdateOffer) return;

    this.#hasUpdateOffer = true;
    void vscode.window
      .showErrorMessage(`${failure.message} Update it, or set greybel.daemon.autoUpdate.`, 'Update the daemon')
      .then((choice) => {
        if (choice === undefined) return;

        void this.update(false);
      });
  }

  async update(force: boolean): Promise<void> {
    const port = new Configuration().getSettings().daemon.port;
    let host: DaemonHost;

    try {
      host = await DaemonHost.open(DaemonAccess.createForPort(port));
    } catch (error) {
      void vscode.window.showErrorMessage(`The Greybel daemon can't be updated: ${String(error)}`);

      return;
    }

    try {
      const result = await host.update(ToolchainVersion.VERSION, `^${ToolchainVersion.VERSION}`, force);

      this.#hasUpdateOffer = false;

      const message = result.isReplacement
        ? `The Greybel daemon on port ${port} was updated to greybel ${result.version}.`
        : `The Greybel daemon on port ${port} already runs greybel ${result.version}.`;

      if (!this.#hasPendingReload) {
        void vscode.window.showInformationMessage(message);

        return;
      }

      const reloadLabel = 'Reload window';

      if ((await vscode.window.showInformationMessage(message, reloadLabel)) !== reloadLabel) return;

      await vscode.commands.executeCommand('workbench.action.reloadWindow');
    } catch (error) {
      await this.#reportFailure(error, port);
    } finally {
      host.close();
    }
  }

  async #reportFailure(error: unknown, port: number): Promise<void> {
    const message = DaemonHost.describeUpdateFailure(error, port);
    const isBusy = error instanceof ChannelError && error.failure instanceof UpdateFailure.Busy;

    if (!isBusy) {
      void vscode.window.showErrorMessage(message);

      return;
    }

    const choice = await vscode.window.showWarningMessage(
      `${message} Stopping them ends those runs and builds.`,
      'Stop them and update'
    );

    if (choice === undefined) return;

    await this.update(true);
  }
}

import vscode from 'vscode';
import { ChannelError } from 'duplex-core';
import { DaemonAccess, type DaemonFailure, DaemonHost, UpdateFailure } from 'greybel-daemon-client';

import { Feature } from '../../feature';
import { Configuration } from '../../settings';
import { ToolchainVersion } from '../toolchain/version';

/**
 * Updates the machine's daemon when it is older than this window's toolchain: the command **Greybel: Update the
 * daemon**, and an offer of it when the window can't connect to an older daemon.
 */
export class DaemonUpdate extends Feature {
  static readonly COMMAND = 'greybel.daemon.update';
  readonly #isReloadNeeded: boolean;
  #isOffered = false;

  /** With `isReloadNeeded`, the window runs its WebAssembly programs until it reloads after an update. */
  constructor(isReloadNeeded = false) {
    super();
    this.#isReloadNeeded = isReloadNeeded;
    this.own(vscode.commands.registerCommand(DaemonUpdate.COMMAND, () => this.update(false)));
  }

  /** Offers the update once per window when `failure` is an older daemon's refusal of the window's version. */
  offer(failure: DaemonFailure): void {
    if (!failure.versionRefusal?.isProviderUpdate || this.#isOffered) return;

    this.#isOffered = true;
    void vscode.window
      .showErrorMessage(`${failure.message} Update it, or set greybel.daemon.autoUpdate.`, 'Update the daemon')
      .then((choice) => {
        if (choice === undefined) return;

        void this.update(false);
      });
  }

  /** Updates the daemon to this window's toolchain version; with `force`, the daemon stops its runs and builds. */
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

      this.#isOffered = false;

      const message = result.isReplacement
        ? `The Greybel daemon on port ${port} was updated to greybel ${result.version}.`
        : `The Greybel daemon on port ${port} already runs greybel ${result.version}.`;

      if (!this.#isReloadNeeded) {
        void vscode.window.showInformationMessage(message);

        return;
      }

      const reload = 'Reload window';

      if ((await vscode.window.showInformationMessage(message, reload)) !== reload) return;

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

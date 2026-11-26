import vscode, { Memento } from 'vscode';

import { Feature } from '../../feature';
import type { ExtensionToolchain } from './extension-toolchain';
import { ToolchainVersion } from './version';

export class ToolchainOffer extends Feature {
  static readonly COMMAND = 'greybel.installToolchain';
  static readonly #KEY = 'toolchainOffer';

  readonly #toolchain: ExtensionToolchain;
  readonly #state: Memento;

  constructor(toolchain: ExtensionToolchain, state: Memento) {
    super();
    this.#toolchain = toolchain;
    this.#state = state;
    this.own(vscode.commands.registerCommand(ToolchainOffer.COMMAND, () => this.install()));
  }

  async show(): Promise<void> {
    if (this.#state.get<boolean>(ToolchainOffer.#KEY) === true) return;

    await this.#state.update(ToolchainOffer.#KEY, true);

    const size = await this.#toolchain.getDownloadSize().catch(() => undefined);
    const downloadLabel = `Download${size === undefined ? '' : ` (${Math.round(size / 1_000_000)} MB)`}`;
    const choice = await vscode.window.showInformationMessage(
      `Greybel runs its WebAssembly programs. Its native program greybel ${ToolchainVersion.VERSION} adds importing into and ` +
        'running in Grey Hack, game setup, and a mock world saved and shared with the other windows. Download it ' +
        `into ${this.#toolchain.folder}? The command "Greybel: Install the native programs" does it later.`,
      downloadLabel,
      'Not now'
    );

    if (choice !== downloadLabel) return;

    await this.install();
  }

  async install(): Promise<void> {
    try {
      await vscode.window.withProgress(
        { location: vscode.ProgressLocation.Notification, title: 'Greybel' },
        (progress) => this.#toolchain.install((message) => progress.report({ message }))
      );
    } catch (error) {
      void vscode.window.showErrorMessage(
        `Greybel couldn't install greybel ${ToolchainVersion.VERSION}: ${error instanceof Error ? error.message : String(error)}`
      );

      return;
    }

    const reloadLabel = 'Reload window';

    if (
      (await vscode.window.showInformationMessage(`greybel ${ToolchainVersion.VERSION} is installed.`, reloadLabel)) !==
      reloadLabel
    ) {
      return;
    }

    await vscode.commands.executeCommand('workbench.action.reloadWindow');
  }
}

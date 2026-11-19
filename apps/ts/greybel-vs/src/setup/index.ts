import vscode, { type Uri } from 'vscode';

import { Feature } from '../feature';
import { GameSetupOffer } from './offer';
import { SetupPanel } from './panel';
import { SetupTool } from './tool';

/** `Greybel: Set up Grey Hack`: opens the setup page, which runs the extension's greyhack-setup. */
export class GameSetupCommand extends Feature {
  readonly #extensionUri: Uri;
  readonly #tool: SetupTool;
  #panel: SetupPanel | undefined;

  constructor(extensionUri: Uri, binary: string) {
    super();
    this.#extensionUri = extensionUri;
    this.#tool = new SetupTool(binary);

    this.own(
      vscode.commands.registerCommand(GameSetupOffer.COMMAND, () => this.#open()),
      {
        dispose: () => this.#panel?.dispose()
      }
    );
  }

  #open(): void {
    if (this.#panel !== undefined) {
      this.#panel.panel.reveal();

      return;
    }

    const panel = new SetupPanel(this.#extensionUri, this.#tool);

    this.#panel = panel;
    panel.panel.onDidDispose(() => {
      if (this.#panel !== panel) return;
      this.#panel = undefined;
    });
  }
}

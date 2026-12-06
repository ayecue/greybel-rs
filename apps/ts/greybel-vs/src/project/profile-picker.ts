import vscode, { ConfigurationTarget, StatusBarAlignment, Uri } from 'vscode';

import { Feature } from '../feature';
import type { ProjectReader } from './reader';

const NO_PROFILE = 'No profile';

export class ProfilePicker extends Feature {
  readonly #projects: ProjectReader;
  readonly #item = vscode.window.createStatusBarItem('greybel.profile', StatusBarAlignment.Left);

  constructor(projects: ProjectReader) {
    super();
    this.#projects = projects;
    this.#item.name = 'Greybel profile';
    this.#item.command = 'greybel.selectProfile';
    this.#item.tooltip = 'The greybel.json profile used by builds and runs';

    this.register(
      this.#item,
      vscode.window.onDidChangeActiveTextEditor(() => this.#show()),
      vscode.workspace.onDidChangeConfiguration((event) => {
        if (!event.affectsConfiguration('greybel.profile')) return;
        this.#show();
      }),
      vscode.commands.registerCommand('greybel.selectProfile', (uri?: Uri) => this.#selectProfile(uri))
    );

    this.#show();
  }

  #show(): void {
    const document = vscode.window.activeTextEditor?.document;

    if (document?.languageId !== 'greyscript') {
      this.#item.hide();

      return;
    }

    this.#item.text = `$(versions) ${this.#projects.getProfile(document.uri) ?? NO_PROFILE}`;
    this.#item.show();
  }

  async #selectProfile(uri?: Uri): Promise<void> {
    const documentUri = uri ?? vscode.window.activeTextEditor?.document.uri;

    if (documentUri === undefined) return;

    const profiles = await this.#projects.getProfiles(documentUri);

    if (profiles.length === 0) {
      void vscode.window.showInformationMessage("The project's greybel.json has no profiles.");

      return;
    }

    const choice = await vscode.window.showQuickPick([NO_PROFILE, ...profiles], {
      placeHolder: this.#projects.getProfile(documentUri) ?? NO_PROFILE,
      title: 'Profile used by builds and runs'
    });

    if (choice === undefined) return;

    await this.#select(documentUri, choice === NO_PROFILE ? undefined : choice);
  }

  async #select(documentUri: Uri, profile: string | undefined): Promise<void> {
    const folder = vscode.workspace.getWorkspaceFolder(documentUri);
    const configuration = vscode.workspace.getConfiguration('greybel', documentUri);

    await configuration.update(
      'profile',
      profile,
      folder === undefined ? ConfigurationTarget.Global : ConfigurationTarget.WorkspaceFolder
    );
  }
}

import vscode, { FileType, Uri, WorkspaceFolder } from 'vscode';

import { Feature } from './feature';
import type { ProjectReader } from './project';

const FILE_NAME = 'greybel.json';
const REPLACE = 'Replace';

/**
 * Creates and opens greybel.json in a workspace or explorer folder. The entry is the active GreyScript file or one
 * detected by the language server.
 */
export class CreateManifestCommand extends Feature {
  readonly #projects: ProjectReader;

  constructor(projects: ProjectReader) {
    super();
    this.#projects = projects;
    this.own(vscode.commands.registerCommand('greybel.createManifest', (uri?: Uri) => this.#create(uri)));
  }

  async #create(uri: Uri | undefined): Promise<void> {
    const folder = uri ?? (await this.#pickWorkspaceFolder())?.uri;

    if (folder === undefined) return;

    const file = Uri.joinPath(folder, FILE_NAME);

    if ((await this.#exists(file)) && !(await this.#confirmReplace(file))) {
      await vscode.window.showTextDocument(file);

      return;
    }

    const files = (await vscode.workspace.fs.readDirectory(folder))
      .filter(([, type]) => type === FileType.File)
      .map(([name]) => name);
    const manifest = await this.#projects.getNewManifest(files, this.#activeEntry(folder));

    await vscode.workspace.fs.writeFile(file, new TextEncoder().encode(manifest.text));
    await vscode.window.showTextDocument(file);

    if (manifest.entries.length === 0) {
      void vscode.window.showInformationMessage(
        `Created ${FILE_NAME} without an entry: list the files to build and run in "entries".`
      );
    }
  }

  async #pickWorkspaceFolder(): Promise<WorkspaceFolder | undefined> {
    const folders = vscode.workspace.workspaceFolders ?? [];

    if (folders.length === 0) {
      void vscode.window.showErrorMessage(`Open a folder to create its ${FILE_NAME}.`);

      return undefined;
    }

    return folders.length === 1
      ? folders[0]
      : await vscode.window.showWorkspaceFolderPick({ placeHolder: `The folder of the new ${FILE_NAME}` });
  }

  /** Returns the active GreyScript file's path relative to `folder`, or undefined when it isn't in `folder`. */
  #activeEntry(folder: Uri): string[] | undefined {
    const document = vscode.window.activeTextEditor?.document;
    const prefix = `${folder.path.replace(/\/$/, '')}/`;

    if (document?.languageId !== 'greyscript' || document.uri.scheme !== folder.scheme) return undefined;
    if (!document.uri.path.startsWith(prefix)) return undefined;

    return [document.uri.path.slice(prefix.length)];
  }

  async #exists(file: Uri): Promise<boolean> {
    try {
      await vscode.workspace.fs.stat(file);

      return true;
    } catch {
      return false;
    }
  }

  async #confirmReplace(file: Uri): Promise<boolean> {
    const choice = await vscode.window.showWarningMessage(
      `${vscode.workspace.asRelativePath(file)} already exists. Replace it?`,
      { modal: true },
      REPLACE
    );

    return choice === REPLACE;
  }
}

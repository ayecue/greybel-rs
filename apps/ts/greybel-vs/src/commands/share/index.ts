import { EditorService, Workspace } from 'greybel-editor-service-client';
import vscode, { Uri } from 'vscode';

import { Feature } from '../../feature';
import type { ProjectReader } from '../../project';
import { SharePath } from './paths';

const MANIFEST_NAME = 'greybel.json';
const OPEN_LINK = 'Open link';

export class ShareCommand extends Feature {
  readonly #projects: ProjectReader;
  readonly #service = new EditorService(process.env.EDITOR_SERVICE_URL ?? '');

  constructor(projects: ProjectReader) {
    super();
    this.#projects = projects;
    this.own(vscode.commands.registerCommand('greybel.share', (uri?: Uri) => this.#share(uri)));
  }

  async #share(documentUri: Uri | undefined = vscode.window.activeTextEditor?.document?.uri): Promise<void> {
    if (documentUri === undefined) return;

    try {
      const workspace = await this.#createWorkspace(documentUri);
      const response = await this.#service.saveWorkspace(workspace);
      const link = `${process.env.GREYBEL_EDITOR_URL}?id=${response.id}`;
      const count = Object.keys(workspace.files).length;

      await vscode.env.clipboard.writeText(link);

      const choice = await vscode.window.showInformationMessage(
        `Editor link for ${count} ${count === 1 ? 'file' : 'files'} created and copied to the clipboard.`,
        { modal: false },
        OPEN_LINK
      );

      if (choice === OPEN_LINK) await vscode.env.openExternal(Uri.parse(link));
    } catch (error: unknown) {
      vscode.window.showErrorMessage(
        `Couldn't share the file: ${error instanceof Error ? error.message : String(error)}`
      );
    }
  }

  async #createWorkspace(document: Uri): Promise<Workspace> {
    const project = await this.#projects.read(document);
    const scripts = [document, ...(await this.#projects.getImportedFiles(document))];
    const manifest = project.root === undefined ? undefined : Uri.joinPath(Uri.from(project.root), MANIFEST_NAME);
    const base = SharePath.findBase(
      [...scripts, ...(manifest === undefined ? [] : [manifest])],
      Uri.from(project.folder)
    );
    const files: Record<string, string> = {};

    for (const script of scripts) {
      files[SharePath.getRelativePath(base, script)] = (await vscode.workspace.openTextDocument(script)).getText();
    }

    if (manifest !== undefined) {
      files[SharePath.getRelativePath(base, manifest)] = new TextDecoder().decode(
        await vscode.workspace.fs.readFile(manifest)
      );
    }

    return new Workspace({ entry: SharePath.getRelativePath(base, document), files });
  }
}

import { Import } from 'greybel-builder';
import vscode, { Uri } from 'vscode';

import { DeployProgressReport } from './builder/deploy-progress-report';
import { BuildFailureReporter } from './builder/error-message';
import type { BuilderTaskRunner } from './builder/task-runner';
import { Feature } from './feature';
import { IngameDirectoryPicker } from './helper/get-ingame-directory';
import type { ProjectReader } from './project';
import { Configuration } from './settings';

export class ImportCommand extends Feature {
  readonly #projects: ProjectReader;
  readonly #tasks: BuilderTaskRunner;
  readonly #errors = new BuildFailureReporter();

  constructor(tasks: BuilderTaskRunner, projects: ProjectReader) {
    super();
    this.#projects = projects;
    this.#tasks = tasks;

    this.own(vscode.commands.registerCommand('greybel.import', (uri?: Uri) => this.#import(uri)));
  }

  async #import(uri: Uri | undefined = vscode.window.activeTextEditor?.document?.uri): Promise<void> {
    if (!uri) {
      vscode.window.showErrorMessage('Choose a file or a folder to import.');

      return;
    }

    const { root, files } = await this.#collectFiles(uri);

    if (files.length === 0) {
      vscode.window.showInformationMessage('No files found to import.');

      return;
    }

    const config = new Configuration();

    try {
      const project = await this.#projects.read(files[0]!);
      const picker = new IngameDirectoryPicker(config);
      const ingameDirectory = (await picker.get(project.manifest.build.ingameDirectory)).path;
      const message = new Import({
        root: root.toString(),
        files: files.map((file) => file.toString()),
        ingameDirectory,
        port: config.get('createIngame.port')
      });
      const count = await vscode.window.withProgress(
        {
          location: vscode.ProgressLocation.Notification,
          title: `Importing ${files.length} ${files.length === 1 ? 'file' : 'files'} into Grey Hack at ${ingameDirectory}`,
          cancellable: true
        },
        (progress, cancellation) =>
          this.#tasks.import(message, { cancellation, report: new DeployProgressReport(progress) })
      );

      vscode.window.showInformationMessage(`Imported ${count} ${count === 1 ? 'file' : 'files'} into Grey Hack.`);
    } catch (error) {
      this.#errors.show(error);
    }
  }

  /** Returns files imported from `uri` and the root for their game-relative paths. */
  async #collectFiles(uri: Uri): Promise<{ root: Uri; files: Uri[] }> {
    const stat = await vscode.workspace.fs.stat(uri);

    if (stat.type === vscode.FileType.Directory) {
      return { root: uri, files: await vscode.workspace.findFiles(new vscode.RelativePattern(uri, '**/*')) };
    }

    return { root: Uri.joinPath(uri, '..'), files: stat.type === vscode.FileType.File ? [uri] : [] };
  }
}

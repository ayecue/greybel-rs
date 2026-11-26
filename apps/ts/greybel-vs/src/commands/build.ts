import vscode, { Uri } from 'vscode';
import { URI } from 'vscode-uri';

import { BuildFailureReporter } from '../builder/error-message';
import type { BuilderTaskRunner } from '../builder/task-runner';
import type { JobList } from '../jobs/job-list';
import { Feature } from '../feature';
import { IngameDirectoryPicker } from '../workspace/ingame-directory-picker';
import { Watcher } from '../workspace/watcher';
import type { ProjectReader, Project } from '../project';
import { Configuration } from '../settings';

export class BuildCommand extends Feature {
  readonly #projects: ProjectReader;
  readonly #tasks: BuilderTaskRunner;
  readonly #jobs: JobList;
  readonly #errors = new BuildFailureReporter();

  constructor(tasks: BuilderTaskRunner, projects: ProjectReader, jobs: JobList) {
    super();
    this.#projects = projects;
    this.#tasks = tasks;
    this.#jobs = jobs;

    this.own(
      vscode.commands.registerCommand('greybel.buildFileFromContext', (uri?: Uri) => this.#buildFileFromContext(uri)),
      vscode.commands.registerCommand('greybel.buildRootFile', (uri?: Uri) => this.#buildRootFile(uri)),
      new Watcher(
        () => this.#buildRootFile(),
        (uri) => this.#isSource(uri)
      )
    );
  }

  async #build(target: Uri): Promise<void> {
    const document = vscode.workspace.textDocuments.find((doc) => doc.uri.toString() === target.toString());

    if (document?.isDirty) await document.save();
    await vscode.workspace.saveAll(false);

    const config = new Configuration();
    const deploy = config.getSettings().createIngame.active;

    try {
      const project = await this.#projects.read(target);
      const picker = new IngameDirectoryPicker(config);
      const ingameDirectory = (await picker.get(project.manifest.build.ingameDirectory)).path;
      const message = project.createBuild([URI.from(target)], {
        ingameDirectory,
        deployPort: deploy ? config.getSettings().createIngame.port : undefined
      });
      const name = vscode.workspace.asRelativePath(target);
      const result = await this.#jobs.run(
        {
          kind: 'build',
          title: deploy ? `Building ${name} and importing it into Grey Hack at ${ingameDirectory}` : `Building ${name}`,
          group: BuildFailureReporter.JOB_GROUP,
          notification: deploy,
          describeFailure: (error) => this.#errors.describe(error)
        },
        (control) => this.#tasks.build(message, control)
      );
      const output = Uri.from(project.getOutputFolder());

      try {
        await vscode.workspace.fs.delete(output, { recursive: true });
      } catch {}

      await vscode.workspace.fs.createDirectory(output);

      const encoder = new TextEncoder();
      const files = [...result.files, ...result.installer, ...(result.sourceMapIndex ? [result.sourceMapIndex] : [])];

      await Promise.all(
        files.map((file) => vscode.workspace.fs.writeFile(Uri.joinPath(output, file.path), encoder.encode(file.code)))
      );

      const importNote = deploy ? ` and imported into Grey Hack at ${ingameDirectory}` : '';

      vscode.window.showInformationMessage(`Build complete${importNote}. [Open output](${output.toString()}).`);
    } catch (error) {
      this.#errors.show(error);
    }
  }

  async #buildRootFile(sourceUri: Uri | undefined = vscode.window.activeTextEditor?.document?.uri): Promise<void> {
    if (!sourceUri) {
      vscode.window.showErrorMessage("Open a file, or set greybel.json's entries, to build.");

      return;
    }

    const [entry] = (await this.#projects.read(sourceUri)).getEntries();

    await this.#build(entry === undefined ? sourceUri : Uri.from(entry));
  }

  /** Returns whether changing `uri` should rebuild the project entry: it must be a source file outside the build output. */
  async #isSource(uri: Uri): Promise<boolean> {
    const project = await this.#projects.read(uri);

    return this.#isProjectSource(project, uri);
  }

  #isProjectSource(project: Project, uri: Uri): boolean {
    return (
      project.manifest.entries.length > 0 &&
      project.manifest.extensions.some((extension) => uri.path.endsWith(`.${extension}`)) &&
      !uri.path.startsWith(`${project.getOutputFolder().path}/`)
    );
  }

  async #buildFileFromContext(
    sourceUri: Uri | undefined = vscode.window.activeTextEditor?.document?.uri
  ): Promise<void> {
    if (!sourceUri) {
      vscode.window.showErrorMessage('Open a file to build.');

      return;
    }

    await this.#build(sourceUri);
  }
}

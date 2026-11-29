import vscode, { Uri, workspace } from 'vscode';

import { Feature } from '../feature';
import type { JobList } from '../jobs/job-list';
import type { RuntimeLauncher, WorldHost } from '../launcher';
import type { Preview } from '../preview';
import type { ProjectReader } from '../project';
import { Configuration, Environment } from '../settings';
import type { HookVersionWarning } from '../setup/hook-version-warning';
import { RuntimeDebugSession, parseUri } from './session';

export class DebugController extends Feature {
  readonly #projects: ProjectReader;

  constructor(
    launcher: RuntimeLauncher,
    world: WorldHost,
    projects: ProjectReader,
    preview: Preview,
    warning: HookVersionWarning,
    jobs: JobList
  ) {
    super();
    this.#projects = projects;

    this.own(
      vscode.commands.registerCommand('greybel.debug.runFileFromContext', (uri?: Uri) => this.#runFileFromContext(uri)),
      vscode.commands.registerCommand('greybel.debug.debugFileFromContext', (uri?: Uri) =>
        this.#debugFileFromContext(uri)
      ),
      vscode.commands.registerCommand('greybel.debug.runRootFile', (uri?: Uri) => this.#runRootFile(uri)),
      vscode.commands.registerCommand('greybel.debug.debugRootFile', (uri?: Uri) => this.#debugRootFile(uri)),
      vscode.commands.registerCommand('greybel.debug.runWithProfiling', (uri?: Uri) => this.#profileFile(uri)),
      vscode.commands.registerCommand('greybel.debug.getProgramName', () => this.#getProgramName()),
      vscode.debug.registerDebugAdapterDescriptorFactory(
        'greyscript',
        new InlineDebugAdapterFactory(launcher, projects, preview, warning, jobs)
      ),
      vscode.commands.registerCommand('greybel.resetWorld', () =>
        world.reset().catch((error: unknown) => {
          vscode.window.showErrorMessage(
            `The mock world wasn't reset: ${error instanceof Error ? error.message : String(error)}`
          );
        })
      )
    );
  }

  #runFile(sourceUri: Uri | undefined, isDebug: boolean, profile = false): Thenable<boolean> {
    if (!sourceUri) {
      vscode.window.showErrorMessage('Open a file to run.');

      return Promise.resolve(false);
    }

    return vscode.debug.startDebugging(
      workspace.getWorkspaceFolder(sourceUri),
      {
        type: 'greyscript',
        name: profile ? 'Run File with Profiling' : 'Run File',
        request: 'launch',
        program: sourceUri.scheme === 'file' ? sourceUri.fsPath : sourceUri.toString(),
        noDebug: !isDebug,
        profile
      },
      { noDebug: !isDebug }
    );
  }

  #runFileFromContext(sourceUri: Uri = vscode.window.activeTextEditor.document.uri): Thenable<boolean> {
    return this.#runFile(sourceUri, false);
  }

  #debugFileFromContext(sourceUri: Uri = vscode.window.activeTextEditor.document.uri): Thenable<boolean> {
    return this.#runFile(sourceUri, true);
  }

  #profileFile(sourceUri: Uri | undefined = vscode.window.activeTextEditor?.document.uri): Thenable<boolean> {
    return this.#runFile(sourceUri, false, true);
  }

  async #getEntry(sourceUri: Uri | undefined): Promise<Uri | undefined> {
    if (!sourceUri) return undefined;

    const [entry] = (await this.#projects.read(sourceUri)).getEntries();

    return entry === undefined ? sourceUri : Uri.from(entry);
  }

  async #runRootFile(sourceUri: Uri = vscode.window.activeTextEditor?.document.uri): Promise<boolean> {
    return this.#runFile(await this.#getEntry(sourceUri), false);
  }

  async #debugRootFile(sourceUri: Uri = vscode.window.activeTextEditor?.document.uri): Promise<boolean> {
    return this.#runFile(await this.#getEntry(sourceUri), true);
  }

  async #getProgramName(): Promise<string | undefined> {
    const target = vscode.window.activeTextEditor?.document.uri.toString();

    if (target) return target;

    const rootPath = vscode.workspace.rootPath;

    if (!rootPath) {
      const value = await vscode.window.showInputBox({
        placeHolder: 'Enter the full file path',
        value: 'test.src'
      });

      if (!value) return;

      return value;
    }

    const value = await vscode.window.showInputBox({
      placeHolder: 'Enter the name of a .src, .gs, or .ms file in the workspace folder',
      value: 'test.src'
    });

    if (!value) return;

    return Uri.joinPath(Uri.file(rootPath), value).toString();
  }
}

class InlineDebugAdapterFactory implements vscode.DebugAdapterDescriptorFactory {
  readonly #launcher: RuntimeLauncher;
  readonly #projects: ProjectReader;
  readonly #preview: Preview;
  readonly #warning: HookVersionWarning;
  readonly #jobs: JobList;

  constructor(
    launcher: RuntimeLauncher,
    projects: ProjectReader,
    preview: Preview,
    warning: HookVersionWarning,
    jobs: JobList
  ) {
    this.#launcher = launcher;
    this.#projects = projects;
    this.#preview = preview;
    this.#warning = warning;
    this.#jobs = jobs;
  }

  async createDebugAdapterDescriptor(session: vscode.DebugSession): Promise<vscode.DebugAdapterDescriptor> {
    const program: string | undefined = session.configuration.program;
    const document = program === undefined ? session.workspaceFolder?.uri : parseUri(program);
    let seed: string | undefined;

    if (new Configuration().getSettings().interpreter.environmentType === Environment.Mock && document !== undefined) {
      seed = (await this.#projects.read(document)).manifest.run.seed;
    }

    const name = document === undefined ? session.configuration.name : vscode.workspace.asRelativePath(document);
    const title = `${session.configuration.noDebug ? 'Running' : 'Debugging'} ${name}`;

    return new vscode.DebugAdapterInlineImplementation(
      new RuntimeDebugSession(
        await this.#launcher.launch(seed, title),
        this.#projects,
        this.#preview,
        this.#warning,
        this.#jobs
      )
    );
  }
}

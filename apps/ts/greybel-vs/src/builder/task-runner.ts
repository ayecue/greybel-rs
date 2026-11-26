import { EditorChannel as DocumentsChannel } from 'greybel-documents-host-provider';
import {
  type Build,
  type BuildResult,
  CheckGame,
  type DeployProgress,
  EditorChannel,
  EditorRouter,
  type GameSession,
  type HookVersionNotice,
  type Import,
  type Transform
} from 'greybel-builder';

import { CancellationError } from 'vscode';

import { type JobControl, JobProgress } from '../jobs/job';
import type { Launcher } from '../launcher';
import type { HookVersionWarning } from '../setup/hook-version-warning';
import { WorkspaceDocumentProvider } from '../workspace/document-provider';

class BuilderEditor extends EditorRouter {
  readonly #warning: HookVersionWarning;
  readonly #control: JobControl | undefined;

  constructor(warning: HookVersionWarning, control: JobControl | undefined) {
    super();
    this.#warning = warning;
    this.#control = control;
  }

  override handleHookVersionNotice(notice: HookVersionNotice): void {
    this.#warning.show(notice);
  }

  override handleDeployProgress(progress: DeployProgress): void {
    this.#control?.report(JobProgress.createFromDeploy(progress));
  }
}

export class BuilderTaskRunner {
  readonly #launcher: Launcher;
  readonly #warning: HookVersionWarning;

  constructor(launcher: Launcher, warning: HookVersionWarning) {
    this.#launcher = launcher;
    this.#warning = warning;
  }

  /** Cancelling stops the builder, which makes the message hook dispose its build. */
  build(message: Build, control?: JobControl): Promise<BuildResult> {
    return this.#run((builder) => builder.send(message), control);
  }

  /** Cancelling stops the builder, which makes the message hook dispose its build. */
  import(message: Import, control?: JobControl): Promise<number> {
    return this.#run((builder) => builder.send(message), control);
  }

  checkGame(port: number): Promise<GameSession> {
    return this.#run((builder) => builder.send(new CheckGame({ port })));
  }

  transform(message: Transform): Promise<string> {
    return this.#run((builder) => builder.send(message));
  }

  async #run<T>(runTask: (builder: EditorChannel) => Promise<T>, control?: JobControl): Promise<T> {
    const peer = await this.#launcher.launch();
    const builder = new EditorChannel(peer.transport).use(new BuilderEditor(this.#warning, control));
    const cancellation = control?.cancellation;
    const stopListener = cancellation?.onCancellationRequested(() => peer.stop());

    new DocumentsChannel(peer.transport).use(new WorkspaceDocumentProvider());
    try {
      return await runTask(builder);
    } catch (error) {
      if (cancellation?.isCancellationRequested) throw new CancellationError();

      throw error;
    } finally {
      stopListener?.dispose();
      builder.close();
      peer.stop();
    }
  }
}

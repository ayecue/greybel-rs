import { EditorChannel as DocumentsChannel } from 'greybel-documents-host-provider';
import {
  type Build,
  type BuildResult,
  type DeployProgress,
  EditorChannel,
  EditorRouter,
  type HookVersionNotice,
  type Import,
  type Transform
} from 'greybel-builder';

import { type CancellationToken, CancellationError } from 'vscode';

import type { Launcher } from '../launcher';
import type { HookVersionWarning } from '../setup/hook-version-warning';
import { WorkspaceDocumentProvider } from '../workspace-document-provider';
import type { DeployProgressReport } from './deploy-progress-report';

/** Cancels a build or import into Grey Hack, and shows its progress. */
export interface DeployControl {
  cancellation: CancellationToken;
  report: DeployProgressReport;
}

class BuilderEditor extends EditorRouter {
  readonly #warning: HookVersionWarning;
  readonly #report: DeployProgressReport | undefined;

  constructor(warning: HookVersionWarning, report: DeployProgressReport | undefined) {
    super();
    this.#warning = warning;
    this.#report = report;
  }

  override onHookVersionNotice(notice: HookVersionNotice): void {
    this.#warning.show(notice);
  }

  override onDeployProgress(progress: DeployProgress): void {
    this.#report?.show(progress);
  }
}

/** Runs each build, import and transformation in a builder of its own. */
export class BuilderTaskRunner {
  readonly #launcher: Launcher;
  readonly #warning: HookVersionWarning;

  constructor(launcher: Launcher, warning: HookVersionWarning) {
    this.#launcher = launcher;
    this.#warning = warning;
  }

  /**
   * Builds; a deployment shows its progress in `control`, and cancelling stops the builder, which makes the message
   * hook dispose its build.
   */
  build(message: Build, control?: DeployControl): Promise<BuildResult> {
    return this.#run((builder) => builder.send(message), control);
  }

  /** Imports, showing the progress in `control`; cancelling stops the builder, and the message hook its build. */
  import(message: Import, control?: DeployControl): Promise<number> {
    return this.#run((builder) => builder.send(message), control);
  }

  transform(message: Transform): Promise<string> {
    return this.#run((builder) => builder.send(message));
  }

  async #run<T>(task: (builder: EditorChannel) => Promise<T>, control?: DeployControl): Promise<T> {
    const peer = this.#launcher.launch();
    const builder = new EditorChannel(peer.transport).use(new BuilderEditor(this.#warning, control?.report));
    const cancellation = control?.cancellation;
    const stop = cancellation?.onCancellationRequested(() => peer.stop());

    new DocumentsChannel(peer.transport).use(new WorkspaceDocumentProvider());
    try {
      return await task(builder);
    } catch (error) {
      if (cancellation?.isCancellationRequested) throw new CancellationError();

      throw error;
    } finally {
      stop?.dispose();
      builder.close();
      peer.stop();
    }
  }
}

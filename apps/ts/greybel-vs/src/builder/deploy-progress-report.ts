import { type DeployProgress, DeployStage } from 'greybel-builder';
import type { Progress } from 'vscode';

const STAGE_TEXTS: Record<DeployStage, string> = {
  [DeployStage.Upload]: 'Sending files to the message hook',
  [DeployStage.Allocation]: 'Opening CodeEditor and Terminal in Grey Hack',
  [DeployStage.PreScript]: 'Creating the folders in Grey Hack',
  [DeployStage.FileCreation]: 'Creating files in Grey Hack',
  [DeployStage.PostScript]: 'Compiling in Grey Hack',
  [DeployStage.Cleanup]: 'Closing CodeEditor and Terminal in Grey Hack'
};

/**
 * Shows a deployment's progress in a VS Code progress notification: the stage text with its file count, and a bar
 * that fills while the game creates the files.
 */
export class DeployProgressReport {
  readonly #progress: Progress<{ message?: string; increment?: number }>;
  #fileCount = 0;

  constructor(progress: Progress<{ message?: string; increment?: number }>) {
    this.#progress = progress;
  }

  /** Text of `progress`, as in `Creating files in Grey Hack: 120 of 250 (/root/app/lib.src)`. */
  static describe(progress: DeployProgress): string {
    const count = progress.total > 0 ? `: ${progress.done} of ${progress.total}` : '';
    const path = progress.path !== undefined ? ` (${progress.path})` : '';

    return `${STAGE_TEXTS[progress.stage]}${count}${path}`;
  }

  show(progress: DeployProgress): void {
    let increment: number | undefined;

    if (progress.stage === DeployStage.FileCreation && progress.total > 0) {
      increment = ((progress.done - this.#fileCount) / progress.total) * 100;
      this.#fileCount = progress.done;
    }

    this.#progress.report({ message: DeployProgressReport.describe(progress), increment });
  }
}

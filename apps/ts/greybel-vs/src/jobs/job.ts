import { type DeployProgress, DeployStage } from 'greybel-builder';
import { CancellationError, type CancellationToken } from 'vscode';

export type JobKind = 'build' | 'import' | 'run' | 'debug';

export type JobOutcome = 'success' | 'failure' | 'cancellation' | 'replacement';

const STAGE_TEXTS: Record<DeployStage, string> = {
  [DeployStage.Upload]: 'Sending files to the message hook',
  [DeployStage.Allocation]: 'Opening CodeEditor and Terminal in Grey Hack',
  [DeployStage.PreScript]: 'Creating the folders in Grey Hack',
  [DeployStage.FileCreation]: 'Creating files in Grey Hack',
  [DeployStage.PostScript]: 'Compiling in Grey Hack',
  [DeployStage.Cleanup]: 'Closing CodeEditor and Terminal in Grey Hack'
};

export class JobProgress {
  constructor(
    readonly text: string,
    readonly count?: number,
    readonly total?: number
  ) {}

  static createFromDeploy(progress: DeployProgress): JobProgress {
    const count = progress.total > 0 ? `: ${progress.done} of ${progress.total}` : '';
    const path = progress.path !== undefined ? ` (${progress.path})` : '';
    const text = `${STAGE_TEXTS[progress.stage]}${count}${path}`;

    return progress.total > 0 ? new JobProgress(text, progress.done, progress.total) : new JobProgress(text);
  }
}

export interface JobRecord {
  readonly id: number;
  readonly kind: JobKind;
  readonly title: string;
  readonly start: number;
  end?: number;
  outcome?: JobOutcome;
  /** Failure message, or the text of the last progress report. */
  message?: string;
  progress?: JobProgress;
}

export interface JobControl {
  readonly cancellation: CancellationToken;
  report(progress: JobProgress): void;
}

export class JobReplacement extends CancellationError {}

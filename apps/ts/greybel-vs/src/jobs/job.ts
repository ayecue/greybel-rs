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

/** What a running job is doing, with the count of items done when the stage has items. */
export class JobProgress {
  constructor(
    readonly text: string,
    readonly count?: number,
    readonly total?: number
  ) {}

  /** Progress of a deployment, as in `Creating files in Grey Hack: 120 of 250 (/root/app/lib.src)`. */
  static ofDeploy(progress: DeployProgress): JobProgress {
    const count = progress.total > 0 ? `: ${progress.done} of ${progress.total}` : '';
    const path = progress.path !== undefined ? ` (${progress.path})` : '';
    const text = `${STAGE_TEXTS[progress.stage]}${count}${path}`;

    return progress.total > 0 ? new JobProgress(text, progress.done, progress.total) : new JobProgress(text);
  }
}

/** A job as the job list stores it: what it is, when it ran, and how it ended. */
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

/** Cancels a running job and shows its progress. */
export interface JobControl {
  readonly cancellation: CancellationToken;
  report(progress: JobProgress): void;
}

/** The cancellation of a job because a newer job of the same group started. */
export class JobReplacement extends CancellationError {}

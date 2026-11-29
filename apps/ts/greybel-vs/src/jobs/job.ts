import { type DeployProgress, DeployStage } from 'greybel-builder';
import { CancellationError, type CancellationToken, type DebugConfiguration } from 'vscode';

import type { TerminalLineLimits } from '../project';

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

export interface JobDetail {
  readonly label: string;
  readonly value: string;
}

export interface ProfileSourceLocation {
  readonly uri: string;
  readonly line: number;
  readonly character: number;
}

export interface JobFunctionProfile {
  readonly name: string;
  readonly location?: ProfileSourceLocation;
  readonly calls: number;
  readonly totalMicroseconds: number;
  readonly selfMicroseconds: number;
  readonly waitMicroseconds: number;
}

export interface JobProfile {
  readonly functions: readonly JobFunctionProfile[];
}

export interface DebugRerun {
  readonly kind: 'debug';
  readonly folder?: string;
  readonly configuration: DebugConfiguration & { readonly noDebug?: boolean };
}

export interface BuildRerun {
  readonly kind: 'build';
  readonly entry: string;
  readonly profile?: string;
}

export type JobRerun = DebugRerun | BuildRerun;

export interface JobOutput {
  readonly label: string;
  readonly lineLimits?: TerminalLineLimits;
  /** Binary-encoded `Output` values after the last clear, capped by the preview. */
  readonly data: number[];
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
  details: JobDetail[];
  rerun?: JobRerun;
  profile?: JobProfile;
  outputSource?: number;
  output?: JobOutput;
}

export interface JobControl {
  readonly cancellation: CancellationToken;
  report(progress: JobProgress): void;
  describe(details: readonly JobDetail[]): void;
  addDetail(detail: JobDetail): void;
  setProfile(profile: JobProfile): void;
}

export class JobReplacement extends CancellationError {}

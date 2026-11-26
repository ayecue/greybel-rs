import vscode, { CancellationError, CancellationTokenSource, type Memento } from 'vscode';

import {
  type JobControl,
  type JobKind,
  type JobOutcome,
  type JobProgress,
  type JobRecord,
  JobReplacement
} from './job';

export interface JobOptions {
  readonly kind: JobKind;
  readonly title: string;
  /** A job of the same group cancels the running one and starts once it has ended. */
  readonly group?: string;
  readonly notification?: boolean;
  readonly describeFailure?: (error: unknown) => string;
}

export interface JobHandle extends JobControl {
  finish(outcome: JobOutcome, message?: string): void;
}

interface ActiveJob {
  readonly record: JobRecord;
  readonly group: string | undefined;
  readonly source: CancellationTokenSource;
  readonly completion: Promise<void>;
  hasReplacement: boolean;
  end(): void;
}

export class JobList implements vscode.Disposable {
  static readonly HISTORY_LENGTH = 20;
  static readonly #STATE_KEY = 'greybel.jobs';

  readonly #state: Memento;
  readonly #activeJobs = new Map<number, ActiveJob>();
  readonly #history: JobRecord[];
  readonly #changes = new vscode.EventEmitter<void>();
  #nextId: number;

  readonly onDidChange = this.#changes.event;

  constructor(state: Memento) {
    this.#state = state;
    this.#history = state.get<JobRecord[]>(JobList.#STATE_KEY, []).slice(0, JobList.HISTORY_LENGTH);
    this.#nextId = Math.max(0, ...this.#history.map((record) => record.id)) + 1;
  }

  get records(): JobRecord[] {
    return [...[...this.#activeJobs.values()].map((job) => job.record).reverse(), ...this.#history];
  }

  /** Rejects with `JobReplacement` when a newer job of its group replaces it. */
  async run<T>(options: JobOptions, runTask: (control: JobControl) => Promise<T>): Promise<T> {
    const job = this.#add(options);
    const control: JobControl = {
      cancellation: job.source.token,
      report: (progress) => this.#report(job, progress)
    };

    try {
      await this.#replace(job);

      const result = options.notification
        ? await vscode.window.withProgress(
            { location: vscode.ProgressLocation.Notification, title: options.title, cancellable: true },
            (notification, cancellation) => {
              let fraction = 0;

              cancellation.onCancellationRequested(() => job.source.cancel());

              return runTask({
                cancellation: job.source.token,
                report: (progress) => {
                  const nextFraction = progress.total ? (progress.count ?? 0) / progress.total : fraction;

                  notification.report({ message: progress.text, increment: (nextFraction - fraction) * 100 });
                  fraction = nextFraction;
                  this.#report(job, progress);
                }
              });
            }
          )
        : await runTask(control);

      this.#finish(job, 'success');

      return result;
    } catch (error) {
      if (job.hasReplacement) {
        this.#finish(job, 'replacement');

        throw new JobReplacement();
      }

      if (error instanceof CancellationError || job.source.token.isCancellationRequested) {
        this.#finish(job, 'cancellation');

        throw error instanceof CancellationError ? error : new CancellationError();
      }

      this.#finish(job, 'failure', (options.describeFailure ?? JobList.#describeError)(error));

      throw error;
    }
  }

  start(options: JobOptions): JobHandle {
    const job = this.#add(options);

    return {
      cancellation: job.source.token,
      report: (progress) => this.#report(job, progress),
      finish: (outcome, message) => this.#finish(job, outcome, message)
    };
  }

  cancel(id: number): void {
    this.#activeJobs.get(id)?.source.cancel();
  }

  clearHistory(): void {
    this.#history.length = 0;
    void this.#state.update(JobList.#STATE_KEY, []);
    this.#changes.fire();
  }

  dispose(): void {
    for (const job of this.#activeJobs.values()) job.source.cancel();
    this.#changes.dispose();
  }

  #add(options: JobOptions): ActiveJob {
    let end = () => {};

    const completion = new Promise<void>((resolve) => (end = resolve));
    const job: ActiveJob = {
      record: { id: this.#nextId++, kind: options.kind, title: options.title, start: Date.now() },
      group: options.group,
      source: new CancellationTokenSource(),
      completion,
      hasReplacement: false,
      end
    };

    this.#activeJobs.set(job.record.id, job);
    this.#changes.fire();

    return job;
  }

  async #replace(job: ActiveJob): Promise<void> {
    if (job.group === undefined) return;

    const previousJobs = [...this.#activeJobs.values()].filter(
      (otherJob) => otherJob !== job && otherJob.group === job.group && otherJob.record.id < job.record.id
    );

    for (const otherJob of previousJobs) {
      otherJob.hasReplacement = true;
      otherJob.source.cancel();
    }

    await Promise.all(previousJobs.map((otherJob) => otherJob.completion));

    if (job.source.token.isCancellationRequested) throw new CancellationError();
  }

  #report(job: ActiveJob, progress: JobProgress): void {
    job.record.progress = progress;
    this.#changes.fire();
  }

  #finish(job: ActiveJob, outcome: JobOutcome, message?: string): void {
    if (!this.#activeJobs.delete(job.record.id)) return;

    const { progress, ...record } = job.record;

    this.#history.unshift({ ...record, end: Date.now(), outcome, message: message ?? progress?.text });
    this.#history.length = Math.min(this.#history.length, JobList.HISTORY_LENGTH);
    void this.#state.update(JobList.#STATE_KEY, this.#history);
    job.source.dispose();
    job.end();
    this.#changes.fire();
  }

  static #describeError(error: unknown): string {
    return error instanceof Error ? error.message : String(error);
  }
}

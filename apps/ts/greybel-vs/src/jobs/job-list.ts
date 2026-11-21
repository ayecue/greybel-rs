import vscode, { CancellationError, CancellationTokenSource, type Memento } from 'vscode';

import {
  type JobControl,
  type JobKind,
  type JobOutcome,
  type JobProgress,
  type JobRecord,
  JobReplacement
} from './job';

/** How a job runs: its kind and title, the group whose running job it replaces, and whether a notification shows it. */
export interface JobOptions {
  readonly kind: JobKind;
  readonly title: string;
  /** A job of the same group cancels the running one and starts once it has ended. */
  readonly group?: string;
  /** Shows the job in a cancellable progress notification. */
  readonly notification?: boolean;
  /** Text recorded for a failure; defaults to the error's message. */
  readonly describeFailure?: (error: unknown) => string;
}

/** A started job that ends when its owner calls `finish`, such as a debug session. */
export interface JobHandle extends JobControl {
  finish(outcome: JobOutcome, message?: string): void;
}

interface ActiveJob {
  readonly record: JobRecord;
  readonly group: string | undefined;
  readonly source: CancellationTokenSource;
  readonly completion: Promise<void>;
  isReplaced: boolean;
  end(): void;
}

/**
 * Running jobs (builds, imports, runs, debug sessions) and the latest ended ones, stored in `state` across restarts.
 * A job of a group replaces the running job of that group.
 */
export class JobList implements vscode.Disposable {
  static readonly HISTORY_LENGTH = 20;
  static readonly #STATE_KEY = 'greybel.jobs';

  readonly #state: Memento;
  readonly #active = new Map<number, ActiveJob>();
  readonly #history: JobRecord[];
  readonly #changes = new vscode.EventEmitter<void>();
  #nextId: number;

  readonly onDidChange = this.#changes.event;

  constructor(state: Memento) {
    this.#state = state;
    this.#history = state.get<JobRecord[]>(JobList.#STATE_KEY, []).slice(0, JobList.HISTORY_LENGTH);
    this.#nextId = Math.max(0, ...this.#history.map((record) => record.id)) + 1;
  }

  /** Running jobs, the newest first, then ended jobs, the newest first. */
  get records(): JobRecord[] {
    return [...[...this.#active.values()].map((job) => job.record).reverse(), ...this.#history];
  }

  /** Runs `task` as a job; rejects with `JobReplacement` when a newer job of its group replaces it. */
  async run<T>(options: JobOptions, task: (control: JobControl) => Promise<T>): Promise<T> {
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

              return task({
                cancellation: job.source.token,
                report: (progress) => {
                  const next = progress.total ? (progress.count ?? 0) / progress.total : fraction;

                  notification.report({ message: progress.text, increment: (next - fraction) * 100 });
                  fraction = next;
                  this.#report(job, progress);
                }
              });
            }
          )
        : await task(control);

      this.#finish(job, 'success');

      return result;
    } catch (error) {
      if (job.isReplaced) {
        this.#finish(job, 'replacement');

        throw new JobReplacement();
      }

      if (error instanceof CancellationError || job.source.token.isCancellationRequested) {
        this.#finish(job, 'cancellation');

        throw error instanceof CancellationError ? error : new CancellationError();
      }

      this.#finish(job, 'failure', (options.describeFailure ?? JobList.#describe)(error));

      throw error;
    }
  }

  /** Starts a job whose owner ends it with `finish`. */
  start(options: JobOptions): JobHandle {
    const job = this.#add(options);

    return {
      cancellation: job.source.token,
      report: (progress) => this.#report(job, progress),
      finish: (outcome, message) => this.#finish(job, outcome, message)
    };
  }

  /** Cancels the running job `id`. */
  cancel(id: number): void {
    this.#active.get(id)?.source.cancel();
  }

  /** Removes the ended jobs. */
  clearHistory(): void {
    this.#history.length = 0;
    void this.#state.update(JobList.#STATE_KEY, []);
    this.#changes.fire();
  }

  dispose(): void {
    for (const job of this.#active.values()) job.source.cancel();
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
      isReplaced: false,
      end
    };

    this.#active.set(job.record.id, job);
    this.#changes.fire();

    return job;
  }

  /** Cancels the running jobs of `job`'s group and waits until they have ended. */
  async #replace(job: ActiveJob): Promise<void> {
    if (job.group === undefined) return;

    const previous = [...this.#active.values()].filter(
      (other) => other !== job && other.group === job.group && other.record.id < job.record.id
    );

    for (const other of previous) {
      other.isReplaced = true;
      other.source.cancel();
    }

    await Promise.all(previous.map((other) => other.completion));

    if (job.source.token.isCancellationRequested) throw new CancellationError();
  }

  #report(job: ActiveJob, progress: JobProgress): void {
    job.record.progress = progress;
    this.#changes.fire();
  }

  #finish(job: ActiveJob, outcome: JobOutcome, message?: string): void {
    if (!this.#active.delete(job.record.id)) return;

    const { progress, ...record } = job.record;

    this.#history.unshift({ ...record, end: Date.now(), outcome, message: message ?? progress?.text });
    this.#history.length = Math.min(this.#history.length, JobList.HISTORY_LENGTH);
    void this.#state.update(JobList.#STATE_KEY, this.#history);
    job.source.dispose();
    job.end();
    this.#changes.fire();
  }

  static #describe(error: unknown): string {
    return error instanceof Error ? error.message : String(error);
  }
}

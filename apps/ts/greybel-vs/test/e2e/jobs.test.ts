import * as assert from 'assert';
import type { Memento } from 'vscode';

import { JobProgress, JobReplacement } from '../../src/jobs/job';
import { JobList } from '../../src/jobs/job-list';

class MemoryState implements Memento {
  readonly #values = new Map<string, unknown>();

  keys(): readonly string[] {
    return [...this.#values.keys()];
  }

  get<T>(key: string, defaultValue?: T): T {
    return (this.#values.has(key) ? this.#values.get(key) : defaultValue) as T;
  }

  update(key: string, value: unknown): Thenable<void> {
    this.#values.set(key, value);

    return Promise.resolve();
  }
}

/** A task that ends when its job is cancelled, after `stopTime` ms, as a builder that has to stop does. */
function untilCancelled(stopTime = 0) {
  let resolveStart = () => {};

  const start = new Promise<void>((resolve) => (resolveStart = resolve));

  return {
    start,
    task: ({ cancellation }: { cancellation: { onCancellationRequested(listener: () => void): unknown } }) => {
      resolveStart();

      return new Promise<never>((_, reject) => {
        cancellation.onCancellationRequested(() => setTimeout(() => reject(new Error('stopped')), stopTime));
      });
    }
  };
}

describe('the job list', () => {
  it('should cancel the running job of a group and start the new one once it has ended', async () => {
    const jobs = new JobList(new MemoryState());
    const first = untilCancelled(50);
    const order: string[] = [];
    const replaced = jobs.run({ kind: 'build', title: 'first', group: 'build' }, first.task).catch((error) => {
      order.push('first ended');

      return error;
    });

    await first.start;

    const second = await jobs.run({ kind: 'build', title: 'second', group: 'build' }, async () => {
      order.push('second started');

      return 'built';
    });

    assert.ok((await replaced) instanceof JobReplacement);
    assert.strictEqual(second, 'built');
    assert.deepStrictEqual(order, ['first ended', 'second started']);
    assert.deepStrictEqual(
      jobs.records.map((record) => [record.title, record.outcome]),
      [
        ['second', 'success'],
        ['first', 'replacement']
      ]
    );
  });

  it('should replace a job still waiting for the one it replaces', async () => {
    const jobs = new JobList(new MemoryState());
    const first = untilCancelled(50);
    const firstRun = jobs.run({ kind: 'build', title: 'first', group: 'build' }, first.task).catch((error) => error);

    await first.start;

    const secondRun = jobs
      .run({ kind: 'build', title: 'second', group: 'build' }, async () => 'second')
      .catch((error) => error);
    const third = await jobs.run({ kind: 'build', title: 'third', group: 'build' }, async () => 'third');

    assert.ok((await firstRun) instanceof JobReplacement);
    assert.ok((await secondRun) instanceof JobReplacement);
    assert.strictEqual(third, 'third');
  });

  it('should leave a job of another group running', async () => {
    const jobs = new JobList(new MemoryState());
    const run = jobs.start({ kind: 'run', title: 'program' });

    await jobs.run({ kind: 'build', title: 'build', group: 'build' }, async () => 'built');

    assert.strictEqual(run.cancellation.isCancellationRequested, false);
    run.finish('success');
  });

  it('should record a failure with its text and the last progress of a success', async () => {
    const jobs = new JobList(new MemoryState());

    await jobs
      .run({ kind: 'import', title: 'import', describeFailure: () => 'no message hook' }, async () => {
        throw new Error('raw');
      })
      .catch(() => undefined);
    await jobs.run({ kind: 'build', title: 'build' }, async ({ report }) => {
      report(new JobProgress('Creating files in Grey Hack: 2 of 2', 2, 2));
    });

    assert.deepStrictEqual(
      jobs.records.map((record) => [record.outcome, record.message]),
      [
        ['success', 'Creating files in Grey Hack: 2 of 2'],
        ['failure', 'no message hook']
      ]
    );
  });

  it('should keep the latest ended jobs across restarts', async () => {
    const state = new MemoryState();
    const jobs = new JobList(state);

    for (let index = 0; index < JobList.HISTORY_LENGTH + 2; index++) {
      await jobs.run({ kind: 'build', title: `build ${index}` }, async () => undefined);
    }

    const restored = new JobList(state);

    assert.strictEqual(restored.records.length, JobList.HISTORY_LENGTH);
    assert.strictEqual(restored.records[0]?.title, `build ${JobList.HISTORY_LENGTH + 1}`);
    assert.ok(restored.start({ kind: 'run', title: 'next' }) !== undefined);
    assert.strictEqual(
      new Set(restored.records.map((record) => record.id)).size,
      restored.records.length,
      'the ids of new jobs continue after the restored ones'
    );
  });
});

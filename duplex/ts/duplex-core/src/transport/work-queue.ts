import { Fifo } from '../channel/streams/fifo.js';
import { PAUSE_THRESHOLD, RESUME_THRESHOLD } from '../const.js';
import type { Driver } from '../driver/index.js';
import type { Hub, Schedulable } from '../hub/index.js';

export interface Work {
  proceed(): void;
}

export class WorkQueue implements Schedulable {
  readonly #driver: Driver;
  readonly #hub: Hub;
  readonly #queue = new Fifo<Work>();
  #hasPendingTurn = false;
  #inPause = false;

  constructor(driver: Driver, hub: Hub) {
    this.#driver = driver;
    this.#hub = hub;
  }

  enqueue(work: Work): void {
    const queue = this.#queue;

    queue.push(work);
    if (queue.size > PAUSE_THRESHOLD && !this.#inPause) {
      this.#inPause = true;
      this.#driver.pause();
    }

    const joinsQueue = !this.#hasPendingTurn;

    this.#hasPendingTurn = true;
    this.#hub.handleEnqueue(this, joinsQueue);
  }

  clear(): void {
    this.#hub.dropQueuedWork(this.#queue.drain().length);
  }

  get hasMore(): boolean {
    return this.#hasPendingTurn;
  }

  get hasWork(): boolean {
    return this.#queue.size > 0;
  }

  processTurn(limit: number): number {
    const queue = this.#queue;
    let processedCount = 0;

    while (processedCount < limit) {
      const work = queue.shift();

      if (work === undefined) break;
      work.proceed();
      processedCount++;
    }

    if (this.#inPause && queue.size < RESUME_THRESHOLD) {
      this.#inPause = false;
      this.#driver.resume();
    }

    this.#hasPendingTurn = queue.size > 0;

    return processedCount;
  }

  defer(task: () => void): void {
    this.#driver.defer(task);
  }

  scheduleNextTurn(task: () => void): void {
    this.#driver.scheduleNextTurn(task);
  }

  getTime(): number {
    return this.#driver.getTime();
  }
}

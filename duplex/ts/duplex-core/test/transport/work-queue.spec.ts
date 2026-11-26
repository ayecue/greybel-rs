import { describe, expect, it } from 'vitest';

import { Hub } from '../../src/index.js';
import { WorkQueue } from '../../src/transport/work-queue.js';
import { CycleDriver, enqueue, runAll } from '../support/work-queue.js';

describe('processing', () => {
  it('should handle what a transport read once its batch was read, in the order it came', () => {
    const driver = new CycleDriver();
    const workQueue = new WorkQueue(driver, Hub.current);
    const handledItems: number[] = [];

    enqueue(workQueue, handledItems, 3);

    const before = handledItems.length;

    Hub.current.processAfterBatch(workQueue);
    expect(before).toBe(0);
    expect(handledItems).toEqual([0, 1, 2]);
    runAll(driver);
  });

  it('should handle at most its budget in a cycle and go on after other work', () => {
    const driver = new CycleDriver();
    const workQueue = new WorkQueue(driver, Hub.current);
    const handledItems: number[] = [];

    enqueue(workQueue, handledItems, 1500);
    Hub.current.processAfterBatch(workQueue);
    driver.runCycle();

    const firstCycle = handledItems.length;
    const laterTaskCount = driver.later.length;

    driver.runCycle();
    expect(firstCycle).toBe(1024);
    expect(laterTaskCount).toBe(1);
    expect(handledItems.length).toBe(1500);
  });

  it('should stop reading while too much waits to be handled', () => {
    const driver = new CycleDriver();
    const workQueue = new WorkQueue(driver, Hub.current);
    const handledItems: number[] = [];

    enqueue(workQueue, handledItems, 5000);
    Hub.current.processAfterBatch(workQueue);

    const pauseState = driver.pauseState;

    runAll(driver);
    expect(pauseState).toBe(true);
    expect(driver.pauseState).toBe(false);
    expect(handledItems.length).toBe(5000);
  });

  it('should take turns between transports and stop reading only the busy one', () => {
    const busyDriver = new CycleDriver();
    const calmDriver = new CycleDriver();
    const busy = new WorkQueue(busyDriver, Hub.current);
    const calm = new WorkQueue(calmDriver, Hub.current);
    const busyHandledItems: number[] = [];
    const calmHandledItems: number[] = [];

    enqueue(busy, busyHandledItems, 5000);
    enqueue(calm, calmHandledItems, 1);
    Hub.current.processAfterBatch(calm);

    const pauseStates = [busyDriver.pauseState, calmDriver.pauseState];

    busyDriver.runCycle();
    expect(pauseStates).toEqual([true, false]);
    expect(calmHandledItems).toEqual([0]);
    runAll(busyDriver, calmDriver);
    expect(busyHandledItems.length).toBe(5000);
    expect(Hub.current.queuedCount).toBe(0);
  });
});

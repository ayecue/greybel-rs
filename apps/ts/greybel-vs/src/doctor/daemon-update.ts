import { ChannelError } from '@typeport/duplex-core';
import {
  type DaemonAccess,
  DaemonHost,
  type TaskSummary,
  UpdateFailure,
  type UpdateResult
} from 'greybel-daemon-client';

import type { DaemonLink } from '../daemon/link';

export type TaskStopConsent = (message: string, tasks: readonly TaskSummary[]) => Promise<boolean>;

/** Uses the daemon-host protocol supported by every daemon version. */
export class DaemonUpdate {
  readonly #getAccess: () => DaemonAccess;
  readonly #requestTaskStop: TaskStopConsent;
  readonly #link: DaemonLink | undefined;

  constructor(getAccess: () => DaemonAccess, requestTaskStop: TaskStopConsent, link?: DaemonLink) {
    this.#getAccess = getAccess;
    this.#requestTaskStop = requestTaskStop;
    this.#link = link;
  }

  /** The daemon refuses while tasks run unless `requestTaskStop` lets it stop them. */
  run(version: string, reportProgress: (message: string) => void): Promise<UpdateResult> {
    if (this.#link === undefined) return this.#replace(version, reportProgress);

    return this.#link.replace(() => this.#replace(version, reportProgress));
  }

  async #replace(version: string, reportProgress: (message: string) => void): Promise<UpdateResult> {
    const access = this.#getAccess();

    reportProgress(`Replacing the daemon on port ${access.port} with the daemon of greybel ${version}`);

    const host = await DaemonHost.open(access);

    try {
      return await this.#update(host, version, access.port, reportProgress);
    } catch (error) {
      throw new Error(DaemonHost.describeUpdateFailure(error, access.port));
    } finally {
      host.close();
    }
  }

  async #update(
    host: DaemonHost,
    version: string,
    port: number,
    reportProgress: (message: string) => void
  ): Promise<UpdateResult> {
    try {
      return await host.update(version, `^${version}`, false);
    } catch (error) {
      if (!(error instanceof ChannelError && error.failure instanceof UpdateFailure.Busy)) throw error;

      const { tasks } = error.failure;

      if (!(await this.#requestTaskStop(DaemonHost.describeUpdateFailure(error, port), tasks))) throw error;

      reportProgress(`Stopping ${tasks.length === 1 ? 'the task' : `${tasks.length} tasks`} and replacing the daemon`);

      return host.update(version, `^${version}`, true);
    }
  }
}

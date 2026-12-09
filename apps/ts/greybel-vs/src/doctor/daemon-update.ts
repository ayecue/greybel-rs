import { type DaemonAccess, DaemonHost, type UpdateResult } from 'greybel-daemon-client';

/** Uses the daemon-host protocol supported by every daemon version. */
export class DaemonUpdate {
  readonly #getAccess: () => DaemonAccess;

  constructor(getAccess: () => DaemonAccess) {
    this.#getAccess = getAccess;
  }

  /** The daemon refuses while tasks run. */
  async run(version: string, reportProgress: (message: string) => void): Promise<UpdateResult> {
    const access = this.#getAccess();

    reportProgress(`Replacing the daemon on port ${access.port} with the daemon of greybel ${version}`);

    const host = await DaemonHost.open(access);

    try {
      return await host.update(version, `^${version}`, false);
    } catch (error) {
      throw new Error(DaemonHost.describeUpdateFailure(error, access.port));
    } finally {
      host.close();
    }
  }
}

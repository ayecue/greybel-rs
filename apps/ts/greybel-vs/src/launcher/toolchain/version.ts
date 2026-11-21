import { ToolchainRequest } from 'greybel-daemon-client/web';

/** The version of greybel this extension uses, and how its daemon starts. */
export class ToolchainVersion {
  /** The version of greybel this extension is built for, from greybel-cli's Cargo.toml. */
  static readonly VERSION = process.env.GREYBEL_TOOLCHAIN_VERSION ?? '0.0.0';
  /** Seconds without connections and tasks before a daemon the window starts stops. */
  static readonly DAEMON_IDLE_TIMEOUT = 600;

  /** The versions this extension accepts: [`VERSION`], or a newer one of the same minor for 0.x. */
  static get request(): ToolchainRequest {
    return new ToolchainRequest({ version: ToolchainVersion.VERSION, requirement: `^${ToolchainVersion.VERSION}` });
  }
}

import { ToolchainRequest } from 'greybel-daemon-client/web';

export class ToolchainVersion {
  /** From greybel-cli's Cargo.toml. */
  static readonly VERSION = process.env.GREYBEL_TOOLCHAIN_VERSION ?? '0.0.0';
  /** The versions this extension accepts: [`VERSION`], or a newer one of the same minor for 0.x. */
  static get request(): ToolchainRequest {
    return new ToolchainRequest({ version: ToolchainVersion.VERSION, requirement: `^${ToolchainVersion.VERSION}` });
  }
}

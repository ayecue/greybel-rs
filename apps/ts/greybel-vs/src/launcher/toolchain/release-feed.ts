import { JsonReader } from 'typecast-json';

import { ReleaseManifest, type ReleaseAsset } from './release.generated';
import { ToolchainVersion } from './version';

/** The release feed of greybel, with the manifest of [`ToolchainVersion.VERSION`] for this system's target. */
export class ReleaseFeed {
  static readonly URL = 'https://greybel-assets.fra1.digitaloceanspaces.com/releases/greybel';

  readonly #url: string;

  /** The feed at `url`, `GREYBEL_UPDATE_URL` or [`ReleaseFeed.URL`] by default. */
  constructor(url = process.env.GREYBEL_UPDATE_URL || ReleaseFeed.URL) {
    this.#url = url.replace(/\/+$/, '');
  }

  /** The Rust target of this system, which names its files in a release. */
  static getTarget(): string {
    const architecture = process.arch === 'arm64' ? 'aarch64' : 'x86_64';

    switch (process.platform) {
      case 'darwin':
        return `${architecture}-apple-darwin`;
      case 'win32':
        return `${architecture}-pc-windows-msvc`;
      default: {
        const report = process.report?.getReport() as { header?: { glibcVersionRuntime?: string } } | undefined;

        return `${architecture}-unknown-linux-${report?.header?.glibcVersionRuntime === undefined ? 'musl' : 'gnu'}`;
      }
    }
  }

  /** The size of the toolchain's archive and the standalone daemon for this system, in bytes. */
  async getDownloadSize(): Promise<number> {
    const manifest = await this.#manifest();
    const target = ReleaseFeed.getTarget();

    return (manifest.assets[target]?.size ?? 0) + (manifest.daemons[target]?.size ?? 0);
  }

  /** The standalone `greybel-daemon` of [`ToolchainVersion.VERSION`] for this system. */
  async getDaemonAsset(): Promise<ReleaseAsset> {
    const target = ReleaseFeed.getTarget();
    const asset = (await this.#manifest()).daemons[target];

    if (asset === undefined) throw new Error(`greybel ${ToolchainVersion.VERSION} has no greybel-daemon for ${target}`);

    return asset;
  }

  /** [`ToolchainVersion.VERSION`]'s `release.json`, else `latest.json` when it is that version. */
  async #manifest(): Promise<ReleaseManifest> {
    const response = await fetch(`${this.#url}/${ToolchainVersion.VERSION}/release.json`);

    if (response.ok) return ReleaseFeed.#readManifest(await response.text());

    const latest = await fetch(`${this.#url}/latest.json`);

    if (latest.ok) {
      const manifest = ReleaseFeed.#readManifest(await latest.text());

      if (manifest.version === ToolchainVersion.VERSION) return manifest;
    }

    throw new Error(`the release feed has no greybel ${ToolchainVersion.VERSION}`);
  }

  /** The manifest of `text`, checked against the schema's requirements. */
  static #readManifest(text: string): ReleaseManifest {
    return ReleaseManifest.readJson(JsonReader.parse(text, { validates: true }));
  }
}

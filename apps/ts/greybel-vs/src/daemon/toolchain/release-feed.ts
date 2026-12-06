import { JsonReader } from 'typecast-json';

import { ReleaseManifest, type ReleaseAsset } from './release.generated';
import { ToolchainVersion } from './version';

export class ReleaseFeed {
  static readonly URL = 'https://greybel-assets.fra1.digitaloceanspaces.com/releases/greybel';

  readonly #url: string;

  constructor(url = process.env.GREYBEL_UPDATE_URL || ReleaseFeed.URL) {
    this.#url = url.replace(/\/+$/, '');
  }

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

  async getDownloadSize(): Promise<number> {
    const manifest = await this.#fetchManifest();
    const target = ReleaseFeed.getTarget();

    return (manifest.assets[target]?.size ?? 0) + (manifest.daemons[target]?.size ?? 0);
  }

  async getDaemonAsset(): Promise<ReleaseAsset> {
    const target = ReleaseFeed.getTarget();
    const asset = (await this.#fetchManifest()).daemons[target];

    if (asset === undefined) throw new Error(`greybel ${ToolchainVersion.VERSION} has no greybel-daemon for ${target}`);

    return asset;
  }

  async #fetchManifest(): Promise<ReleaseManifest> {
    const response = await fetch(`${this.#url}/${ToolchainVersion.VERSION}/release.json`);

    if (response.ok) return ReleaseFeed.#readManifest(await response.text());

    const latestResponse = await fetch(`${this.#url}/latest.json`);

    if (latestResponse.ok) {
      const manifest = ReleaseFeed.#readManifest(await latestResponse.text());

      if (manifest.version === ToolchainVersion.VERSION) return manifest;
    }

    throw new Error(`the release feed has no greybel ${ToolchainVersion.VERSION}`);
  }

  static #readManifest(text: string): ReleaseManifest {
    return ReleaseManifest.readJson(JsonReader.parse(text, { validates: true }));
  }
}

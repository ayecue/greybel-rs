import { ToolchainVersion } from './version';

/** A file of a release for one Rust target, as `release.json` lists it. */
export interface ReleaseAsset {
  readonly url: string;
  readonly sha256: string;
  readonly size: number;
}

/** A version's `release.json`, or `latest.json`. */
interface ReleaseManifest {
  readonly version: string;
  /** The archives of the toolchain, which the daemon installs. */
  readonly assets: Readonly<Record<string, ReleaseAsset>>;
  /** The standalone `greybel-daemon` program, which the extension starts when no daemon runs. */
  readonly daemons?: Readonly<Record<string, ReleaseAsset>>;
}

/** The release feed of greybel, with the manifest of [`ToolchainVersion.VERSION`] for this system's target. */
export class ReleaseFeed {
  static readonly URL = 'https://greybel-assets.fra1.digitaloceanspaces.com/releases/greybel';

  readonly #url: string;

  /** The feed at `url`, `GREYBEL_UPDATE_URL` or [`ReleaseFeed.URL`] by default. */
  constructor(url = process.env.GREYBEL_UPDATE_URL || ReleaseFeed.URL) {
    this.#url = url.replace(/\/+$/, '');
  }

  /** The Rust target of this system, which names its files in a release. */
  static target(): string {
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
  async downloadSize(): Promise<number> {
    const manifest = await this.#manifest();
    const target = ReleaseFeed.target();

    return (manifest.assets[target]?.size ?? 0) + (manifest.daemons?.[target]?.size ?? 0);
  }

  /** The standalone `greybel-daemon` of [`ToolchainVersion.VERSION`] for this system. */
  async daemon(): Promise<ReleaseAsset> {
    const target = ReleaseFeed.target();
    const asset = (await this.#manifest()).daemons?.[target];

    if (asset === undefined) throw new Error(`greybel ${ToolchainVersion.VERSION} has no greybel-daemon for ${target}`);

    return asset;
  }

  /** [`ToolchainVersion.VERSION`]'s `release.json`, else `latest.json` when it is that version. */
  async #manifest(): Promise<ReleaseManifest> {
    const response = await fetch(`${this.#url}/${ToolchainVersion.VERSION}/release.json`);

    if (response.ok) return (await response.json()) as ReleaseManifest;

    const latest = await fetch(`${this.#url}/latest.json`);

    if (latest.ok) {
      const manifest = (await latest.json()) as ReleaseManifest;

      if (manifest.version === ToolchainVersion.VERSION) return manifest;
    }

    throw new Error(`the release feed has no greybel ${ToolchainVersion.VERSION}`);
  }
}

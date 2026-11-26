import { type Manifest, ManifestText, VsCodeSettingTable } from 'greybel-project';
import vscode, { ConfigurationTarget, Uri, WorkspaceFolder } from 'vscode';

import { Feature } from '../feature';
import { SECTION } from '../settings';
import { BindingTable, type Json, type JsonObject, JsonPath, type SettingBinding } from '../settings/binding';

/** Project settings filename in a workspace folder. */
export const FILE_NAME = 'greybel.json';

/** Reads the extension settings that mirror `greybel.json` values as a `greybel.json`. */
export class ExtensionManifest {
  readonly #bindings = new BindingTable(new VsCodeSettingTable());

  get bindings(): BindingTable {
    return this.#bindings;
  }

  /**
   * The settings of a document without `greybel.json`: the extension settings for `uri` read as `greybel.json` values.
   * Throws greybel-project's `ManifestError` for a setting it rejects.
   */
  read(uri: Uri | undefined): Manifest {
    const manifest = this.#bindings.readJson(vscode.workspace.getConfiguration(SECTION, uri));

    return new ManifestText(JSON.stringify(manifest)).read();
  }
}

/**
 * Synchronizes project settings between workspace folders and their `greybel.json`. Workspace/folder setting
 * changes update `greybel.json`; file edits update folder settings. `greybel.json` takes precedence at startup.
 */
export class SettingsSync extends Feature {
  readonly #bindings: BindingTable;
  /** Queued synchronization operations, serialized to prevent stale reads from overwriting newer writes. */
  #syncs: Promise<void> = Promise.resolve();
  /** Last synchronized `greybel.json` values keyed by workspace-folder URI. */
  readonly #lastSync = new Map<string, JsonObject>();

  readonly #manifest = new ExtensionManifest();

  constructor() {
    super();
    this.#bindings = this.#manifest.bindings;
  }

  /** `ExtensionManifest.read`. */
  createManifest(uri: Uri | undefined): Manifest {
    return this.#manifest.read(uri);
  }

  /** Starts continuous synchronization for every workspace folder's settings and `greybel.json`, until disposed. */
  watch(): void {
    const watcher = vscode.workspace.createFileSystemWatcher(`**/${FILE_NAME}`);
    const onFile = (uri: Uri) => {
      const folder = vscode.workspace.getWorkspaceFolder(uri);

      if (folder === undefined || this.#getFile(folder).toString() !== uri.toString()) return;
      this.#sync(() => this.#toSettings(folder));
    };

    this.own(
      watcher,
      watcher.onDidCreate(onFile),
      watcher.onDidChange(onFile),
      watcher.onDidDelete(onFile),
      vscode.workspace.onDidChangeConfiguration((event) => {
        for (const folder of vscode.workspace.workspaceFolders ?? []) {
          const changes = this.#bindings.values.filter((binding) =>
            event.affectsConfiguration(`${SECTION}.${binding.key}`, folder.uri)
          );

          if (changes.length === 0) continue;
          this.#sync(() => this.#toFile(folder, changes));
        }
      }),
      vscode.workspace.onDidChangeWorkspaceFolders((event) =>
        event.added.forEach((folder) => this.#sync(() => this.#toSettings(folder)))
      )
    );

    for (const folder of vscode.workspace.workspaceFolders ?? []) this.#sync(() => this.#toSettings(folder));
  }

  /** Queues `sync` to run after all earlier synchronization operations complete. */
  #sync(sync: () => Promise<void>): void {
    this.#syncs = this.#syncs.then(sync).catch((error: unknown) => {
      vscode.window.showWarningMessage(`Could not sync settings with ${FILE_NAME}: ${String(error)}`);
    });
  }

  /**
   * Applies `folder`'s `greybel.json` values to differing folder settings and removes values deleted since
   * the last sync. A deleted file clears all synchronized values.
   */
  async #toSettings(folder: WorkspaceFolder): Promise<void> {
    const read = await this.#readManifest(folder);

    if (read === INVALID) return;

    const manifest = read ?? {};
    const lastSync = this.#lastSync.get(folder.uri.toString()) ?? {};
    const configuration = vscode.workspace.getConfiguration(SECTION, folder.uri);

    for (const binding of this.#bindings.values) {
      const value = binding.read(manifest);
      const setting = value === undefined ? undefined : binding.toSetting(value);
      const current = this.#getFolderValue(configuration, binding.key);

      if (value === undefined && (binding.read(lastSync) === undefined || current === undefined)) continue;
      if (value !== undefined && this.#equals(current, setting)) continue;
      await configuration.update(binding.key, setting, ConfigurationTarget.WorkspaceFolder);
    }

    this.#lastSync.set(folder.uri.toString(), manifest);
  }

  /**
   * Writes `changes` for `folder` to `greybel.json` using workspace/folder values, removing unset values.
   * Creates the file only for a defined value and skips invalid JSON.
   */
  async #toFile(folder: WorkspaceFolder, changes: readonly SettingBinding[]): Promise<void> {
    const configuration = vscode.workspace.getConfiguration(SECTION, folder.uri);
    const read = await this.#readManifest(folder);

    if (read === INVALID) return;

    const manifest = read ?? {};
    let dirty = false;

    for (const binding of changes) {
      const setting = this.#getFolderValue(configuration, binding.key);
      const current = binding.read(manifest);

      if (setting === undefined || setting === null) {
        dirty = (current !== undefined && binding.delete(manifest)) || dirty;
        continue;
      }

      const value = binding.toManifestValue(setting);

      if (this.#equals(current, value)) continue;
      binding.write(manifest, value);
      dirty = true;
    }

    if (!dirty) return;

    const text = `${JSON.stringify(manifest, null, 2)}\n`;

    this.#lastSync.set(folder.uri.toString(), manifest);
    await vscode.workspace.fs.writeFile(this.#getFile(folder), new TextEncoder().encode(text));
  }

  #getFile(folder: WorkspaceFolder): Uri {
    return Uri.joinPath(folder.uri, FILE_NAME);
  }

  /** Reads `folder`'s `greybel.json`; returns `undefined` if absent or `INVALID` if it is not a JSON object. */
  async #readManifest(folder: WorkspaceFolder): Promise<JsonObject | typeof INVALID | undefined> {
    let text: string;

    try {
      text = new TextDecoder().decode(await vscode.workspace.fs.readFile(this.#getFile(folder)));
    } catch (error) {
      if (error instanceof vscode.FileSystemError && error.code === 'FileNotFound') return undefined;

      throw error;
    }

    let manifest: Json;

    try {
      manifest = JSON.parse(text) as Json;
    } catch {
      manifest = null;
    }

    if (JsonPath.isObject(manifest)) return manifest;
    vscode.window.showWarningMessage(`${FILE_NAME} of ${folder.name} isn't a JSON object: its settings aren't synced.`);

    return INVALID;
  }

  /** Returns the workspace or folder value of `key`, excluding user and default values. */
  #getFolderValue(configuration: vscode.WorkspaceConfiguration, key: string): Json | undefined {
    const inspection = configuration.inspect<Json>(key);

    return inspection?.workspaceFolderValue ?? inspection?.workspaceValue;
  }

  /** Returns whether `a` and `b` contain equivalent JSON regardless of key order. */
  #equals(a: Json | undefined, b: Json | undefined): boolean {
    return this.#toStableJson(a) === this.#toStableJson(b);
  }

  #toStableJson(value: Json | undefined): string {
    if (Array.isArray(value)) return `[${value.map((item) => this.#toStableJson(item)).join(',')}]`;
    if (JsonPath.isObject(value)) {
      return `{${Object.keys(value)
        .sort()
        .map((key) => `${JSON.stringify(key)}:${this.#toStableJson(value[key])}`)
        .join(',')}}`;
    }

    return JSON.stringify(value ?? null);
  }
}

/** Marker returned for a `greybel.json` that is not a JSON object. */
const INVALID = Symbol('invalid');

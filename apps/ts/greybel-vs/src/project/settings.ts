import { type Manifest, ManifestText, VsCodeSettingTable } from 'greybel-project';
import vscode, { ConfigurationTarget, Uri, WorkspaceFolder } from 'vscode';

import { Feature } from '../feature';
import { SECTION } from '../settings/configuration';
import { BindingTable, type Json, type JsonObject, JsonPath, type SettingBinding } from '../settings/binding';

export const FILE_NAME = 'greybel.json';

export class ExtensionManifest {
  readonly #bindings = new BindingTable(new VsCodeSettingTable());

  get bindings(): BindingTable {
    return this.#bindings;
  }

  read(uri: Uri | undefined): Manifest {
    const manifest = this.#bindings.readJson(vscode.workspace.getConfiguration(SECTION, uri));

    return new ManifestText(JSON.stringify(manifest)).read();
  }
}

/** Synchronizes folder settings and `greybel.json` both ways; `greybel.json` takes precedence at startup. */
export class SettingsSync extends Feature {
  readonly #bindings: BindingTable;
  /** Queued synchronization operations, serialized to prevent stale reads from overwriting newer writes. */
  #syncQueue: Promise<void> = Promise.resolve();
  readonly #lastSyncedValues = new Map<string, JsonObject>();
  /** The text each folder's file got from this sync's last write; its file events carry no change. */
  readonly #writtenTexts = new Map<string, string>();

  readonly #manifest = new ExtensionManifest();

  constructor() {
    super();
    this.#bindings = this.#manifest.bindings;
  }

  createManifest(uri: Uri | undefined): Manifest {
    return this.#manifest.read(uri);
  }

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

  #sync(sync: () => Promise<void>): void {
    this.#syncQueue = this.#syncQueue.then(sync).catch((error: unknown) => {
      vscode.window.showWarningMessage(`Could not sync settings with ${FILE_NAME}: ${String(error)}`);
    });
  }

  async #toSettings(folder: WorkspaceFolder): Promise<void> {
    const text = await this.#readText(folder);
    const folderKey = folder.uri.toString();

    // A file event of this sync's own write can arrive after the settings changed again, and would revert them.
    if (text !== undefined && text === this.#writtenTexts.get(folderKey)) return;
    this.#writtenTexts.delete(folderKey);

    const readResult = this.#parseManifest(folder, text);

    if (readResult === INVALID) return;

    const manifest = readResult ?? {};
    const lastSyncedValues = this.#lastSyncedValues.get(folder.uri.toString()) ?? {};
    const configuration = vscode.workspace.getConfiguration(SECTION, folder.uri);

    for (const binding of this.#bindings.values) {
      const value = binding.read(manifest);
      const setting = value === undefined ? undefined : binding.convertToSetting(value);
      const current = this.#getFolderValue(configuration, binding.key);

      if (value === undefined && (binding.read(lastSyncedValues) === undefined || current === undefined)) continue;
      if (value !== undefined && this.#equals(current, setting)) continue;
      await configuration.update(binding.key, setting, ConfigurationTarget.WorkspaceFolder);
    }

    this.#lastSyncedValues.set(folder.uri.toString(), manifest);
  }

  async #toFile(folder: WorkspaceFolder, changes: readonly SettingBinding[]): Promise<void> {
    for (let attempt = 1; ; attempt++) {
      const text = await this.#readText(folder);
      const readResult = this.#parseManifest(folder, text);

      if (readResult === INVALID) return;

      const manifest = readResult ?? {};

      if (!this.#mergeSettings(folder, changes, manifest)) return;

      // Another program can write the file while this merges into it: merge into its newest text instead.
      if (attempt < WRITE_ATTEMPTS && (await this.#readText(folder)) !== text) continue;

      const newText = `${JSON.stringify(manifest, null, 2)}\n`;

      this.#lastSyncedValues.set(folder.uri.toString(), manifest);
      this.#writtenTexts.set(folder.uri.toString(), newText);
      await vscode.workspace.fs.writeFile(this.#getFile(folder), new TextEncoder().encode(newText));

      return;
    }
  }

  /** Merges the settings of `changes` into `manifest` and returns whether it changed. */
  #mergeSettings(folder: WorkspaceFolder, changes: readonly SettingBinding[], manifest: JsonObject): boolean {
    const configuration = vscode.workspace.getConfiguration(SECTION, folder.uri);
    let isChanged = false;

    for (const binding of changes) {
      const setting = this.#getFolderValue(configuration, binding.key);
      const current = binding.read(manifest);

      if (setting === undefined || setting === null) {
        isChanged = (current !== undefined && binding.delete(manifest)) || isChanged;
        continue;
      }

      // A setting can show less than the file contains, such as only the first of the entries: compare it with the
      // file as the setting shows it, so writing it back doesn't drop the other entries.
      if (current !== undefined && this.#equals(binding.convertToSetting(current), setting)) continue;

      const value = binding.convertToManifestValue(setting);

      if (this.#equals(current, value)) continue;
      binding.write(manifest, value);
      isChanged = true;
    }

    return isChanged;
  }

  #getFile(folder: WorkspaceFolder): Uri {
    return Uri.joinPath(folder.uri, FILE_NAME);
  }

  async #readText(folder: WorkspaceFolder): Promise<string | undefined> {
    try {
      return new TextDecoder().decode(await vscode.workspace.fs.readFile(this.#getFile(folder)));
    } catch (error) {
      if (error instanceof vscode.FileSystemError && error.code === 'FileNotFound') return undefined;

      throw error;
    }
  }

  #parseManifest(folder: WorkspaceFolder, text: string | undefined): JsonObject | typeof INVALID | undefined {
    if (text === undefined) return undefined;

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

  #getFolderValue(configuration: vscode.WorkspaceConfiguration, key: string): Json | undefined {
    const inspection = configuration.inspect<Json>(key);

    return inspection?.workspaceFolderValue ?? inspection?.workspaceValue;
  }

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

const INVALID = Symbol('invalid');

const WRITE_ATTEMPTS = 3;

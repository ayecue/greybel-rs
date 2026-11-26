import { BaseManifest, Project, ProjectError } from 'greybel-project';
import vscode, { Uri } from 'vscode';
import { URI } from 'vscode-uri';

import { Configuration } from '../settings';
import type { SettingsSync } from './settings';

export { BuildMode } from 'greybel-project';
export type { Manifest, Project, TerminalLineLimits } from 'greybel-project';

export interface ProjectServer {
  sendRequest<R>(method: string, params: unknown): Promise<R>;
}

/** The `greybel.json` of a new project. */
export interface NewManifest {
  readonly text: string;
  readonly entries: readonly string[];
}

/** Reads the projects of documents through greybel-project, with VS Code's file system. */
export class ProjectReader {
  readonly #server: Promise<ProjectServer>;
  readonly #settings: SettingsSync;

  constructor(server: Promise<ProjectServer>, settings: SettingsSync) {
    this.#server = server;
    this.#settings = settings;
  }

  /**
   * The project of `uri` with the profile of its settings; without `greybel.json`, the extension's settings, with
   * paths relative to the workspace folder. Throws greybel-project's `ProjectError`.
   */
  read(uri: Uri): Promise<Project> {
    return this.#open(uri, this.getProfile(uri));
  }

  getProfile(uri: Uri): string | undefined {
    const { profile } = new Configuration(uri).getSettings();

    return profile === '' ? undefined : profile;
  }

  /** The files `uri` imports, directly or through other imported files, in import order. */
  async getImportedFiles(uri: Uri): Promise<Uri[]> {
    const server = await this.#server;
    const uris = await server.sendRequest<string[]>('custom/imported-files', { uri: uri.toString() });

    return uris.map((value) => Uri.parse(value));
  }

  /**
   * The `greybel.json` of a new project whose folder contains the files named `files`: with `entries`, or else the
   * folder's main file or its only GreyScript file.
   */
  getNewManifest(files: string[], entries: string[] | undefined): NewManifest {
    const entry = BaseManifest.detectEntry(files);
    const manifest = new BaseManifest(entries ?? (entry === undefined ? [] : [entry]));

    return { text: manifest.getText(), entries: manifest.entries };
  }

  async getProfiles(uri: Uri): Promise<string[]> {
    return Object.keys((await this.#open(uri, undefined)).manifest.profiles);
  }

  #open(uri: Uri, profile: string | undefined): Promise<Project> {
    let fallback;

    try {
      fallback = this.#settings.createManifest(uri);
    } catch (error) {
      throw new ProjectError('the greybel settings of VS Code', error as Error);
    }

    const folder = vscode.workspace.getWorkspaceFolder(uri)?.uri ?? Uri.joinPath(uri, '..');

    return Project.open(URI.from(uri), {
      folder: URI.from(folder),
      profile,
      fallback,
      read: (file) => ProjectReader.#readText(file)
    });
  }

  /** The text of `uri`; none for a missing file or a scheme without a file system, such as `untitled`. */
  static async #readText(uri: URI): Promise<string | undefined> {
    if (vscode.workspace.fs.isWritableFileSystem(uri.scheme) === undefined) return undefined;

    try {
      return new TextDecoder().decode(await vscode.workspace.fs.readFile(Uri.from(uri)));
    } catch (error) {
      if (error instanceof vscode.FileSystemError && error.code === 'FileNotFound') return undefined;

      throw error;
    }
  }
}

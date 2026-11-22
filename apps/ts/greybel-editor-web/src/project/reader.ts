import type { LSPClient } from '@codemirror/lsp-client';
import { ManifestText, Project } from 'greybel-project';
import { URI } from 'vscode-uri';

import type { ProjectFiles } from '../project-files.js';
import { MANIFEST_PATH } from './content.js';
import type { ProjectEvent } from './event.js';
import type { LanguageServerSettings } from './language-server-settings.js';
import { MANIFEST_TEMPLATE } from './manifest.js';
import { ManifestProblem } from './manifest-problem.js';

const DELAY = 300;

/**
 * Opens the editor's projects with greybel-project and passes the settings of the root `greybel.json` to the language
 * server. `current` retains the last valid project while `greybel.json` has an error. Projects are cached per folder
 * and profile until a `greybel.json` or a non-script file changes, since it may be an `#envar` file.
 */
export class ProjectReader {
  /** Resolves after the first read, valid or not. */
  readonly ready: Promise<void>;

  readonly #client: LSPClient;
  readonly #files: ProjectFiles;
  readonly #languageServerSettings: LanguageServerSettings;
  readonly #listeners = new Set<() => void>();
  readonly #unsubscribe: () => void;
  readonly #reads = new Map<string, Promise<Project>>();

  #current: Project | undefined;
  #problem: ManifestProblem | undefined;
  #timer: ReturnType<typeof setTimeout> | undefined;
  /** Discards the results of older refreshes. */
  #refreshes = 0;

  constructor(client: LSPClient, files: ProjectFiles, languageServerSettings: LanguageServerSettings) {
    this.#client = client;
    this.#files = files;
    this.#languageServerSettings = languageServerSettings;
    this.#unsubscribe = files.subscribe((event) => {
      const paths = ProjectReader.#getChangedPaths(event);

      if (paths.every((path) => this.#isScript(path))) return;
      this.#reads.clear();
      if (!paths.some((path) => files.paths.isManifest(path))) return;
      clearTimeout(this.#timer);
      this.#timer = setTimeout(() => void this.#refresh(), DELAY);
    });
    this.ready = this.#refresh();
  }

  get current(): Project | undefined {
    return this.#current;
  }

  get problem(): ManifestProblem | undefined {
    return this.#problem;
  }

  subscribe(listener: () => void): () => void {
    this.#listeners.add(listener);

    return () => this.#listeners.delete(listener);
  }

  /** The project of the file at `path`, with `profile`. Throws the `greybel.json` error as an `Error`. */
  async read(path: string, profile?: string): Promise<Project> {
    try {
      return await this.#request(path, profile);
    } catch (error) {
      throw new Error(ManifestProblem.of(error, this.#files.paths).toString());
    }
  }

  close(): void {
    clearTimeout(this.#timer);
    this.#unsubscribe();
  }

  static #getChangedPaths(event: ProjectEvent): string[] {
    if (event.kind === 'edit') return [event.path];

    return event.kind === 'files' ? event.changes.map(({ path }) => path) : [];
  }

  #isScript(path: string): boolean {
    const extensions = this.#current?.manifest.extensions ?? ['src', 'gs', 'ms'];

    return !this.#files.paths.isManifest(path) && extensions.some((extension) => path.endsWith(`.${extension}`));
  }

  #request(path: string, profile: string | undefined): Promise<Project> {
    const key = `${path.slice(0, path.lastIndexOf('/') + 1)}\n${profile ?? ''}`;
    const previous = this.#reads.get(key);

    if (previous !== undefined) return previous;

    const read = this.#open(path, profile);

    this.#reads.set(key, read);
    read.catch(() => this.#reads.delete(key));

    return read;
  }

  #open(path: string, profile: string | undefined): Promise<Project> {
    const paths = this.#files.paths;
    const read = (uri: URI) => {
      const file = paths.toPath(uri.toString());

      return Promise.resolve(file === undefined ? undefined : this.#files.read(file));
    };

    return Project.open(URI.parse(paths.toUri(path)), {
      folder: URI.parse(paths.rootUri),
      profile,
      fallback: new ManifestText(MANIFEST_TEMPLATE).read(),
      read
    });
  }

  async #refresh(): Promise<void> {
    const refresh = ++this.#refreshes;

    try {
      const project = await this.#request(MANIFEST_PATH, undefined);

      if (refresh !== this.#refreshes) return;
      this.#current = project;
      this.#problem = undefined;
      this.#client.notification('workspace/didChangeConfiguration', {
        settings: { greybel: this.#languageServerSettings.createSettings(project.manifest) }
      });
    } catch (error) {
      if (refresh !== this.#refreshes) return;
      this.#problem = ManifestProblem.of(error, this.#files.paths);
    }

    for (const listener of this.#listeners) listener();
  }
}

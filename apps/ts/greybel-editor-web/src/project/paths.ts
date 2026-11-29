import { URI } from 'vscode-uri';

import { MANIFEST_PATH } from './content.js';

export class PathResolver {
  readonly #root = URI.file('/');

  get rootUri(): string {
    return this.#root.toString();
  }

  resolveUri(path: string): string {
    return URI.file(`/${path}`).toString();
  }

  resolvePath(uri: string): string | undefined {
    let target: URI;

    try {
      target = URI.parse(uri, true);
    } catch {
      return undefined;
    }

    if (target.scheme !== this.#root.scheme || target.authority !== '' || !target.path.startsWith('/')) {
      return undefined;
    }

    return target.path.slice(1);
  }

  findProblem(path: string): string | undefined {
    if (path === '') return 'A file needs a name.';
    if (path.startsWith('/') || path.endsWith('/')) return 'A path neither starts nor ends with a slash.';

    const segments = path.split('/');

    if (segments.some((segment) => segment === '' || segment === '.' || segment === '..')) {
      return 'A path has no empty, "." or ".." folder.';
    }

    if (!this.isProjectFile(path)) {
      return `${path} isn't a script: scripts end in .src, .gs or .ms; other files are ${MANIFEST_PATH} and .env files.`;
    }

    return undefined;
  }

  normalize(text: string): string {
    return text.trim().replaceAll('\\', '/');
  }

  isProjectFile(path: string): boolean {
    return /\.(src|gs|ms|env)$/.test(path) || this.isManifest(path);
  }

  /** Also matches the `greybel.json` of a nested folder. */
  isManifest(path: string): boolean {
    return path === MANIFEST_PATH || path.endsWith(`/${MANIFEST_PATH}`);
  }
}

import { Uri } from 'vscode';

import { UriPath } from '../../uri-path';

export class SharePath {
  static findBase(uris: readonly Uri[], folder: Uri): Uri {
    const folderPath = UriPath.get(folder).replace(/\/$/, '');

    if (uris.every((uri) => UriPath.get(uri).startsWith(`${folderPath}/`))) return folder;

    const folders = uris.map((uri) => UriPath.get(uri).split('/').slice(0, -1));
    const commonSegments = folders.reduce((prefix, segments) => {
      let length = 0;

      while (length < prefix.length && prefix[length] === segments[length]) length++;

      return prefix.slice(0, length);
    });
    const path = commonSegments.join('/');

    if (!path) throw new Error("Can't share files that have no common folder.");

    return uris[0]!.with({ path });
  }

  static getRelativePath(base: Uri, uri: Uri): string {
    const basePath = UriPath.get(base);
    const prefix = basePath.endsWith('/') ? basePath : `${basePath}/`;

    if (!UriPath.get(uri).startsWith(prefix)) {
      throw new Error("Can't share a file outside the common folder.");
    }

    return uri.path.slice(prefix.length);
  }
}

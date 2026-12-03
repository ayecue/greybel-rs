import { EditorRouter, type FindFiles, type ReadBinaryFile, type ReadFile } from 'greybel-documents-host-provider';
import { crlf, LF } from 'crlf-normalize';
import { RelativePattern, Uri, workspace } from 'vscode';

export class WorkspaceDocumentProvider extends EditorRouter {
  async readText(uri: Uri): Promise<string | null> {
    try {
      return crlf(new TextDecoder().decode(await workspace.fs.readFile(uri)), LF);
    } catch {
      return null;
    }
  }

  async findFiles(include: string, exclude?: string, folder?: string): Promise<string[]> {
    const base = folder === undefined ? undefined : Uri.parse(folder);
    const uris =
      base === undefined
        ? await workspace.findFiles(include, exclude)
        : await workspace.findFiles(
            new RelativePattern(base, include),
            exclude === undefined ? undefined : new RelativePattern(base, exclude)
          );

    return uris.map((uri) => uri.toString());
  }

  override handleReadFile(message: ReadFile): Promise<string | null> {
    return this.readText(Uri.parse(message.uri));
  }

  override async handleReadBinaryFile(message: ReadBinaryFile): Promise<Uint8Array | null> {
    try {
      return await workspace.fs.readFile(Uri.parse(message.uri));
    } catch {
      return null;
    }
  }

  override handleFindFiles(message: FindFiles): Promise<string[]> {
    return this.findFiles(message.include, message.exclude ?? undefined, message.folder ?? undefined);
  }
}

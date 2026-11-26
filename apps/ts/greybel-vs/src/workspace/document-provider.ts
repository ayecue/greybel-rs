import { EditorRouter, type FindFiles, type ReadFile } from 'greybel-documents-host-provider';
import { crlf, LF } from 'crlf-normalize';
import { Uri, workspace } from 'vscode';

export class WorkspaceDocumentProvider extends EditorRouter {
  async readText(uri: Uri): Promise<string | null> {
    try {
      return crlf(new TextDecoder().decode(await workspace.fs.readFile(uri)), LF);
    } catch {
      return null;
    }
  }

  async findFiles(include: string, exclude?: string): Promise<string[]> {
    const uris = await workspace.findFiles(include, exclude);

    return uris.map((uri) => uri.toString());
  }

  override handleReadFile(message: ReadFile): Promise<string | null> {
    return this.readText(Uri.parse(message.uri));
  }

  override handleFindFiles(message: FindFiles): Promise<string[]> {
    return this.findFiles(message.include, message.exclude ?? undefined);
  }
}

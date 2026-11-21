import { EditorRouter, type FindFiles, type ReadFile } from 'greybel-documents-host-provider';
import { crlf, LF } from 'crlf-normalize';
import { Uri, workspace } from 'vscode';

/** The workspace's files for the programs that read them: the builder, the runtime and the language server. */
export class WorkspaceDocumentProvider extends EditorRouter {
  /** The text of `uri` with LF line breaks; null when it can't be read. */
  async readText(uri: Uri): Promise<string | null> {
    try {
      return crlf(new TextDecoder().decode(await workspace.fs.readFile(uri)), LF);
    } catch {
      return null;
    }
  }

  /** The files of the workspace that match `include` and not `exclude`. */
  async findFiles(include: string, exclude?: string): Promise<string[]> {
    const uris = await workspace.findFiles(include, exclude);

    return uris.map((uri) => uri.toString());
  }

  override onReadFile(message: ReadFile): Promise<string | null> {
    return this.readText(Uri.parse(message.uri));
  }

  override onFindFiles(message: FindFiles): Promise<string[]> {
    return this.findFiles(message.include, message.exclude ?? undefined);
  }
}

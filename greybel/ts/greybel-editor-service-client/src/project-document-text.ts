import { JsonReader, JsonWriter } from 'typecast-json';

import { ProjectDocument } from './editor-service.generated.js';

/** The JSON text of a `ProjectDocument`, as the web editor stores and links projects of several files. */
export class ProjectDocumentText {
  static readonly MARKER = 'project';
  static readonly VERSION = 1;

  static write(entry: string, files: Readonly<Record<string, string>>): string {
    const writer = new JsonWriter();

    new ProjectDocument({
      entry,
      files: { ...files },
      greybel: ProjectDocumentText.MARKER,
      version: ProjectDocumentText.VERSION
    }).writeJson(writer);

    return writer.getText();
  }

  /** The document of `text`, checked against the schema's requirements; `undefined` for any other text. */
  static read(text: string): ProjectDocument | undefined {
    if (!text.startsWith('{')) return undefined;

    try {
      return ProjectDocument.readJson(JsonReader.parse(text, { validates: true }));
    } catch {
      return undefined;
    }
  }
}

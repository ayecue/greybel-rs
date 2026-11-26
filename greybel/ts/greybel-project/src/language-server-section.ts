import { JsonWriter } from 'typecast-json';

import type { LanguageServerSettings } from './language-server.generated.js';

/** The `greybel` section of greybel-lsp's settings, which an editor sends as JSON. */
export class LanguageServerSection {
  static readonly NAME = 'greybel';

  /** The JSON value of the section with `settings`. */
  static createValue(settings: LanguageServerSettings): unknown {
    const writer = new JsonWriter();

    settings.writeJson(writer);

    return JSON.parse(writer.getText()) as unknown;
  }
}

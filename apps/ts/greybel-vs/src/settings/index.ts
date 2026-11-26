import { VsCodeSettingTable } from 'greybel-project';
import { JsonDecodeError, JsonReader, JsonValidationError } from 'typecast-json';
import vscode, { type Uri } from 'vscode';

import { BindingTable } from './binding';
import { ExtensionSettings } from './extension-settings.generated';

export { Environment, ExtensionSettings } from './extension-settings.generated';

export const SECTION = 'greybel';

/** VS Code supplies the defaults `package.json` declares; project settings come from `./project`. */
export class Configuration {
  static readonly #bindings = new BindingTable(new VsCodeSettingTable(ExtensionSettings));

  readonly #settings: ExtensionSettings;

  constructor(scope?: Uri) {
    const json = Configuration.#bindings.readJson(vscode.workspace.getConfiguration(SECTION, scope));

    try {
      this.#settings = ExtensionSettings.readJson(JsonReader.parse(JSON.stringify(json), { validates: true }));
    } catch (error) {
      if (!(error instanceof JsonDecodeError || error instanceof JsonValidationError)) throw error;

      void vscode.window.showWarningMessage(`Greybel uses its default settings: ${error.message}`);
      this.#settings = new ExtensionSettings({});
    }
  }

  getSettings(): ExtensionSettings {
    return this.#settings;
  }
}

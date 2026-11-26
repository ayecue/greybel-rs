import { VsCodeSettingTable } from 'greybel-project';
import { JsonDecodeError, JsonReader, JsonValidationError } from 'typecast-json';
import vscode, { type Uri } from 'vscode';

import { BindingTable } from './binding';
import { ExtensionSettings } from './extension-settings.generated';

export { Environment, ExtensionSettings } from './extension-settings.generated';

/** Extension configuration section. */
export const SECTION = 'greybel';

/**
 * The extension's own settings, declared by `schemas/greybel-vs`; VS Code supplies the defaults `package.json` declares.
 * Project settings come from `./project`, using `greybel.json` and values synchronized by `SettingsSync`.
 */
export class Configuration {
  static readonly #bindings = new BindingTable(new VsCodeSettingTable(ExtensionSettings));

  readonly #settings: ExtensionSettings;

  /** The settings for `scope`; the defaults, after a warning, when a setting has a value the schema rejects. */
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

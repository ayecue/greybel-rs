import { LanguageServerSection, LanguageServerSettings, VsCodeSettingTable } from 'greybel-project';
import { JsonDecodeError, JsonReader, JsonValidationError } from 'typecast-json';
import vscode, { Disposable, Uri } from 'vscode';
import type { BaseLanguageClient, Middleware } from 'vscode-languageclient/lib/common/api';
import { DidChangeConfigurationNotification } from 'vscode-languageclient/lib/common/api';

import { SECTION } from '../settings';
import { BindingTable } from '../settings/binding';

/**
 * The settings greybel-lsp reads, made from the extension settings that `schemas/language-server`'s `vscode_*` tags
 * name: the `greybel.json` values they mirror as the source settings, and the feature and inlay hint switches.
 */
export class LanguageServerConfiguration {
  readonly #bindings = new BindingTable(new VsCodeSettingTable(LanguageServerSettings));

  /** The client middleware responding to the server's `workspace/configuration` requests for the `greybel` section. */
  createMiddleware(): Middleware {
    return {
      workspace: {
        configuration: async (params, token, next) => {
          const results = await next(params, token);

          if (!Array.isArray(results)) return results;

          return params.items.map((item, index) =>
            item.section === LanguageServerSection.NAME
              ? this.createValue(item.scopeUri === undefined ? undefined : Uri.parse(item.scopeUri))
              : (results[index] as unknown)
          );
        }
      }
    };
  }

  /** Tells the server of `client` to request its settings again whenever an extension setting changes. */
  watch(client: BaseLanguageClient): Disposable {
    return vscode.workspace.onDidChangeConfiguration((event) => {
      if (!event.affectsConfiguration(SECTION)) return;

      void client.sendNotification(DidChangeConfigurationNotification.type, { settings: null });
    });
  }

  /** The `greybel` section for `scope`; the defaults, after a warning, when a setting has a value it rejects. */
  createValue(scope: Uri | undefined): unknown {
    const json = this.#bindings.readJson(vscode.workspace.getConfiguration(SECTION, scope));
    let settings: LanguageServerSettings;

    try {
      settings = LanguageServerSettings.readJson(JsonReader.parse(JSON.stringify(json), { validates: true }));
    } catch (error) {
      if (!(error instanceof JsonDecodeError || error instanceof JsonValidationError)) throw error;

      void vscode.window.showWarningMessage(`The language server uses its default settings: ${error.message}`);
      settings = new LanguageServerSettings({});
    }

    return LanguageServerSection.createValue(settings);
  }
}

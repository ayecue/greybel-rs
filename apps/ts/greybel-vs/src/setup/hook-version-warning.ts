import { GameSetupOffer } from './offer';

/** Warns once per window and version pair that Grey Hack's message hook has another version than this Greybel's. */
export class HookVersionWarning {
  readonly #noticeKeys = new Set<string>();

  show({ version, targetVersion }: { readonly version: string; readonly targetVersion: string }): void {
    const key = `${version} ${targetVersion}`;

    if (this.#noticeKeys.has(key)) return;
    this.#noticeKeys.add(key);

    void GameSetupOffer.show(
      `Grey Hack's message hook is version ${version}, and this Greybel uses ${targetVersion}. Greybel continues, but install the message hook again to update it.`,
      'warning'
    );
  }
}

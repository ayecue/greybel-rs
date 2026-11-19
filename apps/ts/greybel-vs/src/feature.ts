import type { Disposable } from 'vscode';

/** A part of the extension that owns VS Code registrations, such as commands and listeners, disposed with it. */
export abstract class Feature implements Disposable {
  readonly #disposables: Disposable[] = [];

  /** Disposes the registrations, the latest first. */
  dispose(): void {
    for (const disposable of this.#disposables.splice(0).reverse()) disposable.dispose();
  }

  /** Adds disposables to this feature's disposal list. */
  protected own(...disposables: Disposable[]): void {
    this.#disposables.push(...disposables);
  }
}

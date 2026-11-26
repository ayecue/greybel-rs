import type { Disposable } from 'vscode';

export abstract class Feature implements Disposable {
  readonly #disposables: Disposable[] = [];

  dispose(): void {
    for (const disposable of this.#disposables.splice(0).reverse()) disposable.dispose();
  }

  protected own(...disposables: Disposable[]): void {
    this.#disposables.push(...disposables);
  }
}

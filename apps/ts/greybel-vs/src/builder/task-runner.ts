import { EditorChannel as DocumentsChannel } from 'greybel-documents-host-provider';
import {
  type Build,
  type BuildResult,
  EditorChannel,
  EditorRouter,
  type HookVersionNotice,
  type Import,
  type Transform
} from 'greybel-builder';

import type { Launcher } from '../launcher';
import type { HookVersionWarning } from '../setup/hook-version-warning';
import { WorkspaceDocumentProvider } from '../workspace-document-provider';

class BuilderEditor extends EditorRouter {
  readonly #warning: HookVersionWarning;

  constructor(warning: HookVersionWarning) {
    super();
    this.#warning = warning;
  }

  override onHookVersionNotice(notice: HookVersionNotice): void {
    this.#warning.show(notice);
  }
}

/** Runs each build, import and transformation in a builder of its own. */
export class BuilderTaskRunner {
  readonly #launcher: Launcher;
  readonly #warning: HookVersionWarning;

  constructor(launcher: Launcher, warning: HookVersionWarning) {
    this.#launcher = launcher;
    this.#warning = warning;
  }

  build(message: Build): Promise<BuildResult> {
    return this.#run((builder) => builder.send(message));
  }

  import(message: Import): Promise<number> {
    return this.#run((builder) => builder.send(message));
  }

  transform(message: Transform): Promise<string> {
    return this.#run((builder) => builder.send(message));
  }

  async #run<T>(task: (builder: EditorChannel) => Promise<T>): Promise<T> {
    const peer = this.#launcher.launch();
    const builder = new EditorChannel(peer.transport).use(new BuilderEditor(this.#warning));

    new DocumentsChannel(peer.transport).use(new WorkspaceDocumentProvider());
    try {
      return await task(builder);
    } finally {
      builder.close();
      peer.stop();
    }
  }
}

import { ChannelError } from 'duplex-core';
import { ChannelRole, type DaemonSession, relayOf } from 'greybel-daemon-client/web';
import { EditorChannel as DocumentsChannel, MemoryEditor } from 'greybel-documents-host-provider';
import {
  AutoCompile,
  Build,
  BuildFailure,
  Builds,
  type BuildResult,
  EditorChannel,
  EditorRouter,
  MultilineStringStyle,
  Transform,
  TranspileMode,
  TranspileSettings
} from 'greybel-builder';

import type { PageDaemon } from './daemon.js';
import type { Project } from './project.js';
import type { ResolvedSettings } from './project/manifest.js';

class SilentEditor extends EditorRouter {}

/** The builder task of the page's daemon, which the page's builds and transformations share. */
interface BuilderConnection {
  readonly session: DaemonSession;
  readonly builder: EditorChannel;
}

export class Builder {
  readonly #connection: Promise<BuilderConnection>;
  /** The files the builder reads, by URI. */
  readonly #documents = new MemoryEditor();

  constructor(daemon: PageDaemon) {
    this.#connection = daemon
      .start({
        program: 'greybel-builder',
        kind: 'build',
        title: 'Web editor builder',
        relays: [relayOf(Builds.channel, ChannelRole.Provider), relayOf('greybel-documents', ChannelRole.Client)]
      })
      .then((session) => {
        new DocumentsChannel(session.transport).use(this.#documents);

        return { session, builder: new EditorChannel(session.transport).use(new SilentEditor()) };
      });
  }

  async transform(code: string, settings: ResolvedSettings): Promise<string> {
    const { builder } = await this.#connection;

    return builder.send(new Transform({ code, transpile: this.#createTranspileSettings(settings) }));
  }

  /**
   * Builds `entries` of `project` (relative project paths) with `settings` of the root `greybel.json`, as
   * `greybel build` does. Output paths are relative to the entries' common folder.
   */
  async build(project: Project, entries: readonly string[], settings: ResolvedSettings): Promise<BuildResult> {
    const { build, extensions } = settings.manifest;
    const { builder } = await this.#connection;

    this.#documents.files.clear();
    for (const [uri, code] of project.documents) this.#documents.files.set(uri, code);

    return builder.send(
      new Build({
        entries: entries.map((entry) => project.paths.toUri(entry)),
        root: project.paths.rootUri,
        extensions: [...extensions],
        transpile: this.#createTranspileSettings(settings),
        ingameDirectory: build.ingameDirectory,
        outputName: build.outputName ?? undefined,
        autoCompile: build.autoCompile ? new AutoCompile({ allowImport: build.installer.allowImport }) : undefined,
        installerLength: build.installer.active ? build.installer.maxChars : undefined
      })
    );
  }

  close(): void {
    this.#connection.then(
      ({ session }) => session.close(),
      () => undefined
    );
  }

  /** `operation` names what failed, such as `Build` or `Transform`. */
  describeFailure(error: unknown, operation: string): string {
    const failure = error instanceof ChannelError ? (error.failure as unknown) : undefined;

    if (failure instanceof BuildFailure.Invalid) {
      const at = failure.location ? ` at line ${failure.location.line}, character ${failure.location.character}` : '';

      const path = failure.location?.uri ? this.#getPath(failure.location.uri) : undefined;
      const file = path === undefined ? '' : ` in ${path}`;

      return `${operation} error${file}: ${failure.message}${at}`;
    }

    return error instanceof Error ? error.message : String(error);
  }

  #getPath(uri: string): string | undefined {
    return URL.canParse(uri) ? decodeURIComponent(new URL(uri).pathname.slice(1)) : undefined;
  }

  #createTranspileSettings(settings: ResolvedSettings): TranspileSettings {
    const { build, strictMode } = settings.manifest;

    return new TranspileSettings({
      mode: this.#createTranspileMode(settings),
      obfuscation: build.obfuscation,
      strictMode,
      variables: { ...settings.buildVariables },
      excludedNames: [...build.excludedNamespaces],
      disabledSyntax: settings.disabledSyntax,
      multilineStrings: MultilineStringStyle[build.multilineStrings]
    });
  }

  #createTranspileMode({ manifest }: ResolvedSettings): TranspileMode {
    const { build, format } = manifest;

    switch (build.mode) {
      case 'Uglify':
        return new TranspileMode.Uglify({
          disableLiteralsOptimization: build.disableLiteralsOptimization,
          disableNamespacesOptimization: build.disableNamespacesOptimization
        });
      case 'Beautify':
        return new TranspileMode.Beautify({
          retainParentheses: format.retainParentheses,
          indentationSpaces: format.indentation === 'Whitespace' ? format.indentationSpaces : undefined
        });
      default:
        return new TranspileMode.Default();
    }
  }
}

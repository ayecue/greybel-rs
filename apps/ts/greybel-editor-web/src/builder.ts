import { ChannelError } from 'duplex-core';
import { ChannelRole, type DaemonSession, relayOf } from 'greybel-daemon-client/web';
import { EditorChannel as DocumentsChannel, MemoryEditor } from 'greybel-documents-host-provider';
import { BuildFailure, Builds, type BuildResult, EditorChannel, EditorRouter, Transform } from 'greybel-builder';
import type { Project } from 'greybel-project';
import { URI } from 'vscode-uri';

import type { PageDaemon } from './daemon.js';
import type { ProjectFiles } from './project-files.js';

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

  async transform(code: string, project: Project): Promise<string> {
    const { builder } = await this.#connection;

    return builder.send(new Transform({ code, transpile: project.createTranspileSettings() }));
  }

  /**
   * Builds `entries` of `files` (relative project paths) with the settings of `project`, the root `greybel.json`'s,
   * as `greybel build` does. Output paths are relative to the entries' common folder.
   */
  async build(files: ProjectFiles, entries: readonly string[], project: Project): Promise<BuildResult> {
    const { builder } = await this.#connection;

    this.#documents.files.clear();
    for (const [uri, code] of files.documents) this.#documents.files.set(uri, code);

    return builder.send(project.createBuild(entries.map((entry) => URI.parse(files.paths.toUri(entry)))));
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
}

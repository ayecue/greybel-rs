import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'fs';
import { tmpdir } from 'os';
import { dirname, join } from 'path';
import * as vscode from 'vscode';

import { GreybelProgram } from '../../../src/launcher/greybel-program';
import type { PanelEvent, SetupState } from '../../../src/setup/messages';
import { StatusReportText } from '../../../src/setup/report-text';
import type { StatusReport } from '../../../src/setup/setup.generated';
import { SetupSession } from '../../../src/setup/session';
import { SetupTool } from '../../../src/setup/tool';
import { extensionUnderTest } from './webview';

/** A macOS Grey Hack folder with the given files, which `GREY_HACK_PATH` names until it is removed. */
export class FakeGame {
  readonly folder = mkdtempSync(join(tmpdir(), 'greybel-vs-setup-'));
  readonly #previous = process.env.GREY_HACK_PATH;

  constructor(files: readonly string[]) {
    for (const file of ['Grey Hack.app/Contents/Resources/Data/Managed/.keep', ...files]) {
      mkdirSync(dirname(this.path(file)), { recursive: true });
      writeFileSync(this.path(file), '');
    }

    process.env.GREY_HACK_PATH = this.folder;
  }

  path(file: string): string {
    return join(this.folder, file);
  }

  remove(): void {
    if (this.#previous === undefined) {
      delete process.env.GREY_HACK_PATH;
    } else {
      process.env.GREY_HACK_PATH = this.#previous;
    }

    rmSync(this.folder, { recursive: true, force: true });
  }
}

type Window = typeof vscode.window;

/** Replaces `vscode.window.showErrorMessage`, recording the messages. */
export class ErrorMessageStub {
  readonly errors: string[] = [];
  readonly #window = vscode.window as { -readonly [K in keyof Window]: Window[K] };
  readonly #original = vscode.window.showErrorMessage;

  constructor() {
    this.#window.showErrorMessage = (async (message: string) => {
      this.errors.push(message);

      return undefined;
    }) as Window['showErrorMessage'];
  }

  restore(): void {
    this.#window.showErrorMessage = this.#original;
  }
}

/** A setup session on the extension's greyhack-setup, recording the events it sends to the page. */
export class SessionRecorder {
  readonly events: PanelEvent[] = [];
  readonly session = new SetupSession(
    new SetupTool(GreybelProgram.ofExtension(extensionUnderTest().extensionUri)),
    (event) => this.events.push(event)
  );

  getEvents<T extends PanelEvent['type']>(type: T): Extract<PanelEvent, { type: T }>[] {
    return this.events.filter((event): event is Extract<PanelEvent, { type: T }> => event.type === type);
  }

  /** The latest state the page received. */
  get state(): SetupState {
    const state = this.getEvents('state').at(-1)?.state;

    if (state === undefined) throw new Error('the session has sent no state');

    return state;
  }

  /** The status report of the latest state. */
  get report(): StatusReport | null {
    const { reportText } = this.state;

    return reportText === null ? null : StatusReportText.read(reportText);
  }
}

import type { Memento, Uri } from 'vscode';

import { ApiReference } from './api-reference/panel';
import { BuildCommand } from './commands/build';
import { BuilderTaskRunner } from './builder/task-runner';
import { ControlCenter, type GameAccess } from './control-center/view';
import { CreateManifestCommand } from './commands/create-manifest';
import { DebugController } from './debug/controller';
import { Feature } from './feature';
import { JobList } from './jobs/job-list';
import { LibraryDocumentProvider } from './language-server/library-document-provider';
import type { ProgramDispatcher } from './daemon/dispatcher';
import type { WorldStorage } from './daemon/world';
import type { LanguageServerHost } from './language-server/host';
import { NextErrorCommand } from './commands/next-error';
import { ResetWorldCommand } from './commands/reset-world';
import { Preview } from './preview/panel';
import { ProfileLensProvider } from './profiler/code-lens';
import { ProjectReader } from './project/reader';
import { ManifestValidation } from './project/manifest-validation';
import { ProfilePicker } from './project/profile-picker';
import { SettingsSync } from './project/settings';
import { HookVersionWarning } from './setup/hook-version-warning';
import { ShareCommand } from './commands/share';
import { SnippetCommand } from './commands/snippets';
import { TransformCommand } from './commands/transform';

export class FeatureContainer extends Feature {
  readonly projects: ProjectReader;
  readonly builderTasks: BuilderTaskRunner;
  readonly jobs: JobList;
  readonly controlCenter: ControlCenter;
  readonly preview: Preview;

  private constructor(
    extensionUri: Uri,
    dispatcher: ProgramDispatcher,
    languageServer: LanguageServerHost,
    worldStorage: WorldStorage | undefined,
    settings: SettingsSync,
    state: Memento,
    game: GameAccess
  ) {
    super();
    this.jobs = new JobList(state);

    const server = languageServer.start();

    this.projects = new ProjectReader(server, settings);

    const hookVersionWarning = new HookVersionWarning();

    this.builderTasks = new BuilderTaskRunner(dispatcher, hookVersionWarning);
    this.controlCenter = new ControlCenter(
      extensionUri,
      this.jobs,
      dispatcher.world,
      worldStorage,
      this.builderTasks,
      game
    );
    settings.watch();

    this.preview = new Preview(extensionUri, this.jobs);

    this.register(
      this.jobs,
      this.controlCenter,
      new ProfileLensProvider(this.jobs),
      settings,
      new ManifestValidation(),
      new ProfilePicker(this.projects),
      this.preview,
      new DebugController(dispatcher, this.projects, this.preview, hookVersionWarning, this.jobs),
      new BuildCommand(this.builderTasks, this.projects, this.jobs),
      new TransformCommand(this.builderTasks, this.projects),
      new NextErrorCommand(),
      new ResetWorldCommand(dispatcher.world),
      new ApiReference(extensionUri),
      new SnippetCommand(),
      new ShareCommand(this.projects),
      new CreateManifestCommand(),
      new LibraryDocumentProvider(server)
    );
  }

  static create(
    extensionUri: Uri,
    dispatcher: ProgramDispatcher,
    languageServer: LanguageServerHost,
    worldStorage: WorldStorage | undefined,
    state: Memento,
    game: GameAccess
  ): FeatureContainer {
    return new FeatureContainer(
      extensionUri,
      dispatcher,
      languageServer,
      worldStorage,
      new SettingsSync(),
      state,
      game
    );
  }
}

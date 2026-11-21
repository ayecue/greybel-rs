import type { Memento, Uri } from 'vscode';

import { ControlCenter, type GameAccess } from './control-center';

import { ApiReference } from './api-reference';
import { BuildCommand } from './commands/build';
import { BuilderTaskRunner } from './builder/task-runner';
import { CreateManifestCommand } from './commands/create-manifest';
import { DebugController } from './debug';
import { Feature } from './feature';
import { JobList } from './jobs/job-list';
import type { ProgramSuite } from './launcher';
import { NextErrorCommand } from './commands/next-error';
import { Preview } from './preview';
import { ProjectReader } from './project';
import { ProfilePicker } from './project/profile-picker';
import { ProjectSettings } from './project/settings';
import { HookVersionWarning } from './setup/hook-version-warning';
import { ShareCommand } from './commands/share';
import { SnippetCommand } from './commands/snippets';
import { TransformCommand } from './commands/transform';

/** Features shared by the desktop and web extensions, backed by a ProgramSuite. */
export class FeatureContainer extends Feature {
  readonly projects: ProjectReader;
  readonly builderTasks: BuilderTaskRunner;
  readonly jobs: JobList;

  private constructor(
    extensionUri: Uri,
    programs: ProgramSuite,
    settings: ProjectSettings,
    state: Memento,
    game: GameAccess
  ) {
    super();
    this.jobs = new JobList(state);
    this.projects = new ProjectReader(programs.languageServer.start(), settings);

    const hookVersionWarning = new HookVersionWarning();

    this.builderTasks = new BuilderTaskRunner(programs.builder, hookVersionWarning);
    settings.watch();

    const preview = new Preview(extensionUri);

    this.own(
      this.jobs,
      new ControlCenter(extensionUri, this.jobs, programs.world, this.builderTasks, game),
      settings,
      new ProfilePicker(this.projects),
      preview,
      new DebugController(programs.runtime, programs.world, this.projects, preview, hookVersionWarning, this.jobs),
      new BuildCommand(this.builderTasks, this.projects, this.jobs),
      new TransformCommand(this.builderTasks, this.projects),
      new NextErrorCommand(),
      new ApiReference(extensionUri),
      new SnippetCommand(),
      new ShareCommand(this.projects),
      new CreateManifestCommand(this.projects)
    );
  }

  /**
   * Reads the `greybel.json` schema from `extensionUri`, then starts features. `state` stores job history; `game` provides
   * Grey Hack access for the control center.
   */
  static async create(
    extensionUri: Uri,
    programs: ProgramSuite,
    state: Memento,
    game: GameAccess
  ): Promise<FeatureContainer> {
    return new FeatureContainer(extensionUri, programs, await ProjectSettings.load(extensionUri), state, game);
  }
}

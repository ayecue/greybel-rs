import type { Uri } from 'vscode';

import { ApiReference } from './api-reference';
import { BuildCommand } from './build';
import { BuilderTaskRunner } from './builder/task-runner';
import { CreateManifestCommand } from './create-manifest';
import { DebugController } from './debug';
import { Feature } from './feature';
import type { ProgramSuite } from './launcher';
import { NextErrorCommand } from './next-error';
import { Preview } from './preview';
import { ProjectReader } from './project';
import { ProfilePicker } from './project/profile-picker';
import { ProjectSettings } from './project/settings';
import { HookVersionWarning } from './setup/hook-version-warning';
import { ShareCommand } from './share';
import { SnippetCommand } from './snippets';
import { TransformCommand } from './transform';

/** Features shared by the desktop and web extensions, backed by a ProgramSuite. */
export class FeatureContainer extends Feature {
  readonly projects: ProjectReader;
  readonly builderTasks: BuilderTaskRunner;

  private constructor(extensionUri: Uri, programs: ProgramSuite, settings: ProjectSettings) {
    super();
    this.projects = new ProjectReader(programs.languageServer.start(), settings);

    const hookVersionWarning = new HookVersionWarning();

    this.builderTasks = new BuilderTaskRunner(programs.builder, hookVersionWarning);
    settings.watch();

    const preview = new Preview(extensionUri);

    this.own(
      settings,
      new ProfilePicker(this.projects),
      preview,
      new DebugController(programs.runtime, programs.world, this.projects, preview, hookVersionWarning),
      new BuildCommand(this.builderTasks, this.projects),
      new TransformCommand(this.builderTasks, this.projects),
      new NextErrorCommand(),
      new ApiReference(extensionUri),
      new SnippetCommand(),
      new ShareCommand(this.projects),
      new CreateManifestCommand(this.projects)
    );
  }

  /** Reads the schema of `greybel.json` from the extension at `extensionUri`, then starts the features. */
  static async create(extensionUri: Uri, programs: ProgramSuite): Promise<FeatureContainer> {
    return new FeatureContainer(extensionUri, programs, await ProjectSettings.load(extensionUri));
  }
}

import {
  AutoCompile,
  Build,
  MultilineStringStyle as BuiltStyle,
  TranspileMode,
  TranspileSettings
} from 'greybel-builder';
import { Environment, Launch, MultilineStringStyle as LaunchedStyle, RunUser as LaunchedUser } from 'greybel-runtime';
import { URI, Utils } from 'vscode-uri';

import {
  BuildMode,
  Indentation,
  Manifest,
  MultilineStringStyle,
  RunUser,
  SyntaxFeature,
  type VariableSettings
} from './manifest.generated.js';
import { ManifestError } from './manifest-error.js';
import { ManifestText } from './manifest-text.js';
import { ProfileChain } from './profile-chain.js';
import { VariableFile } from './variables.js';

const BUILT_STYLES: Readonly<Record<MultilineStringStyle, BuiltStyle>> = {
  [MultilineStringStyle.Replace]: BuiltStyle.Replace,
  [MultilineStringStyle.Concatenation]: BuiltStyle.Concatenation,
  [MultilineStringStyle.Join]: BuiltStyle.Join
};
const LAUNCHED_STYLES: Readonly<Record<MultilineStringStyle, LaunchedStyle>> = {
  [MultilineStringStyle.Replace]: LaunchedStyle.Replace,
  [MultilineStringStyle.Concatenation]: LaunchedStyle.Concatenation,
  [MultilineStringStyle.Join]: LaunchedStyle.Join
};
const LAUNCHED_USERS: Readonly<Record<RunUser, LaunchedUser>> = {
  [RunUser.User]: LaunchedUser.User,
  [RunUser.Root]: LaunchedUser.Root
};

/** Reads a file's text; undefined when it doesn't exist. */
export type FileRead = (uri: URI) => Promise<string | undefined>;

/** `greybel.json` that can't be read: the file, why, and the 1-based line and column of the problem. */
export class ProjectError extends Error {
  readonly uri: string;
  readonly reason: string;
  readonly line: number;
  readonly column: number;

  constructor(uri: string, error: Error) {
    super(`${uri}: ${error.message}`);
    this.name = 'ProjectError';
    this.uri = uri;
    this.reason = error.message;
    this.line = error instanceof ManifestError ? error.line : 1;
    this.column = error instanceof ManifestError ? error.column : 1;
  }
}

/** Line splitting of the terminals: greyhack-terminal-web's and greyhack-terminal-text's form of `run.lineLimits`. */
export interface TerminalLineLimits {
  readonly textPerLine: number;
  readonly tagsPerLine?: number;
}

/** How a project is opened. */
export interface OpenOptions {
  /** The folder of a project without `greybel.json`: relative paths and absolute imports resolve from it. */
  readonly folder: URI;
  readonly read: FileRead;
  /** Profile of `greybel.json` to apply. */
  readonly profile?: string;
  /** Settings without `greybel.json`; the defaults when omitted. */
  readonly fallback?: Manifest;
}

export interface LaunchOptions {
  readonly debug?: boolean;
  readonly stopOnEntry?: boolean;
  /** Instead of `run.params`. */
  readonly params?: readonly string[];
}

export interface BuildOptions {
  /** Instead of `build.ingameDirectory`. */
  readonly ingameDirectory?: string;
  /** Deploys into the game through the message hook on this port. */
  readonly deployPort?: number;
  /** Instead of `build.mode`. */
  readonly mode?: BuildMode;
}

/**
 * A project: the settings of its `greybel.json`, or of the fallback without one, its folder and the `#envar` values of
 * its builds and runs. Makes the requests of greybel-runtime and greybel-builder as greybel-project in Rust does.
 */
export class Project {
  static readonly FILE_NAME = 'greybel.json';

  /** The folder of `greybel.json`; undefined without one. */
  readonly root: URI | undefined;
  /** The folder relative paths and absolute imports resolve from: `root`, or the options' folder without one. */
  readonly folder: URI;
  readonly manifest: Manifest;
  readonly buildVariables: Readonly<Record<string, string>>;
  readonly runVariables: Readonly<Record<string, string>>;

  private constructor(
    root: URI | undefined,
    folder: URI,
    manifest: Manifest,
    buildVariables: Readonly<Record<string, string>>,
    runVariables: Readonly<Record<string, string>>
  ) {
    this.root = root;
    this.folder = folder;
    this.manifest = manifest;
    this.buildVariables = buildVariables;
    this.runVariables = runVariables;
  }

  /** The `greybel.json` files that may contain the settings of `document`, nearest first. */
  static listLocations(document: URI): URI[] {
    const locations: URI[] = [];
    let folder = Utils.dirname(document);

    for (;;) {
      locations.push(Utils.joinPath(folder, Project.FILE_NAME));

      const parent = Utils.dirname(folder);

      if (parent.toString() === folder.toString()) return locations;
      folder = parent;
    }
  }

  /**
   * The project of `document`: the nearest `greybel.json` above it, or the options' fallback without one, with the
   * options' profile applied, and the `#envar` values its variable files have now. Throws a `ProjectError`.
   */
  static async open(document: URI, options: OpenOptions): Promise<Project> {
    const { root, manifest } = await Project.#discover(document, options);
    const location =
      root === undefined ? 'the defaults (no greybel.json)' : Utils.joinPath(root, Project.FILE_NAME).toString();
    let profileManifest = manifest;

    if (options.profile !== undefined) {
      try {
        profileManifest = new ProfileChain(manifest, options.profile).apply();
      } catch (error) {
        throw new ProjectError(location, error as Error);
      }
    }

    const folder = root ?? options.folder;

    return new Project(
      root,
      folder,
      profileManifest,
      await Project.#readVariables(folder, profileManifest.build.variables, options.read),
      await Project.#readVariables(folder, profileManifest.run.variables, options.read)
    );
  }

  static async #discover(document: URI, options: OpenOptions): Promise<{ root: URI | undefined; manifest: Manifest }> {
    for (const location of Project.listLocations(document)) {
      const text = await options.read(location);

      if (text === undefined) continue;

      try {
        return { root: Utils.dirname(location), manifest: new ManifestText(text).read() };
      } catch (error) {
        throw new ProjectError(location.toString(), error as Error);
      }
    }

    return { root: undefined, manifest: options.fallback ?? new Manifest({}) };
  }

  /** The `#envar` values of `variables`: its files' assignments in order, then its `values`; later ones win. */
  static async #readVariables(
    folder: URI,
    variables: VariableSettings,
    read: FileRead
  ): Promise<Record<string, string>> {
    const values = new Map<string, string>();

    for (const file of variables.files) {
      const text = await read(Utils.resolvePath(folder, file));

      if (text === undefined) continue;
      new VariableFile(text).insertInto(values);
    }

    for (const [name, value] of Object.entries(variables.values)) values.set(name, value);

    return Object.fromEntries([...values].sort(([a], [b]) => Number(a > b) - Number(a < b)));
  }

  /** `path` relative to the project's folder. */
  resolve(path: string): URI {
    return Utils.resolvePath(this.folder, path);
  }

  getEntries(): URI[] {
    return this.manifest.entries.map((entry) => this.resolve(entry));
  }

  /** The folder builds write to. */
  getOutputFolder(): URI {
    return this.resolve(this.manifest.build.output);
  }

  /** The names of the syntax features the project turns off; undefined when every feature is on. */
  get disabledSyntax(): string[] | undefined {
    const names = [...this.manifest.syntax]
      .filter(([, active]) => !active)
      .map(([feature]) => SyntaxFeature.jsonTexts.get(feature)!);

    return names.length === 0 ? undefined : names;
  }

  /** The terminal form of `run.lineLimits`; undefined splits long lines as the game does. */
  get lineLimits(): TerminalLineLimits | undefined {
    const limits = this.manifest.run.lineLimits;

    if (limits === null) return undefined;

    return { textPerLine: limits.textPerLine, tagsPerLine: limits.tagsPerLine ?? undefined };
  }

  createTranspileSettings(mode = this.manifest.build.mode): TranspileSettings {
    const { build, format, strictMode } = this.manifest;

    return new TranspileSettings({
      mode: this.#mapTranspileMode(mode),
      obfuscation: build.obfuscation,
      strictMode,
      variables: { ...this.buildVariables },
      excludedNames: [...build.excludedNamespaces],
      disabledSyntax: this.disabledSyntax,
      multilineStrings: BUILT_STYLES[build.multilineStrings]
    });
  }

  /** Builds `entries`; the in-game output folder and import permission depend on `options.deployPort`. */
  createBuild(entries: readonly URI[], options: BuildOptions = {}): Build {
    const { build, extensions } = this.manifest;
    const allowImport = options.deployPort === undefined ? build.installer.allowImport : build.deploy.allowImport;

    return new Build({
      entries: entries.map((entry) => entry.toString()),
      root: this.folder.toString(),
      extensions: [...extensions],
      transpile: this.createTranspileSettings(options.mode),
      ingameDirectory: options.ingameDirectory ?? build.ingameDirectory,
      outputName: build.outputName ?? undefined,
      autoCompile: build.autoCompile ? new AutoCompile({ allowImport }) : undefined,
      installerLength: build.installer.active ? build.installer.maxChars : undefined,
      deployPort: options.deployPort
    });
  }

  /** The simulated world of `run`, with `seed` instead of `run.seed`; the game on message-hook `port`. */
  createEnvironment(port?: number, seed = this.manifest.run.seed): Environment {
    const { run } = this.manifest;

    return port === undefined
      ? new Environment.Mock({
          seed,
          memoryLimit: run.memoryLimit,
          user: LAUNCHED_USERS[run.user]
        })
      : new Environment.Game({ port });
  }

  createLaunch(entry: URI, environment: Environment, options: LaunchOptions = {}): Launch {
    const { build, extensions, strictMode, run } = this.manifest;

    return new Launch({
      entry: entry.toString(),
      root: this.folder.toString(),
      extensions: [...extensions],
      environment,
      debug: options.debug ?? false,
      stopOnEntry: options.stopOnEntry ?? false,
      params: [...(options.params ?? run.params)],
      variables: { ...this.runVariables },
      strictMode,
      programName: run.programName,
      disabledSyntax: this.disabledSyntax,
      multilineStrings: LAUNCHED_STYLES[build.multilineStrings]
    });
  }

  #mapTranspileMode(mode: BuildMode): TranspileMode {
    const { build, format } = this.manifest;

    switch (mode) {
      case BuildMode.Uglify:
        return new TranspileMode.Uglify({
          disableLiteralsOptimization: build.disableLiteralsOptimization,
          disableNamespacesOptimization: build.disableNamespacesOptimization
        });
      case BuildMode.Beautify:
        return new TranspileMode.Beautify({
          retainParentheses: format.retainParentheses,
          indentationSpaces: format.indentation === Indentation.Whitespace ? format.indentationSpaces : undefined
        });
      default:
        return new TranspileMode.Default();
    }
  }
}

import type { BuildResult, BuiltFile } from 'greybel-builder';
import { useEffect, useReducer, useState } from 'preact/hooks';

import type { Builder } from '../builder.js';
import type { ProjectEditor } from '../editor/view.js';
import { Archive } from '../files/archive.js';
import type { Project } from '../project.js';
import { MANIFEST_PATH } from '../project/content.js';
import type { ProjectSettings } from '../project/settings.js';
import { useServices } from './services.js';
import { usePartChanges } from './wasm-status.js';

export interface TransformPanelConfiguration {
  readonly builder: Builder;
  readonly editor: ProjectEditor;
  readonly project: Project;
  readonly settings: ProjectSettings;
  readonly onFailure: (message: string) => void;
}

type Output =
  { readonly kind: 'transform'; readonly code: string } | { readonly kind: 'build'; readonly files: BuiltFile[] };

/** Output paths without a leading slash, as an archive stores them. */
function toArchivePath(path: string): string {
  return path.replace(/^\/+/, '');
}

export function TransformPanel({ builder, editor, project, settings, onFailure }: TransformPanelConfiguration) {
  const [output, setOutput] = useState<Output>({ kind: 'transform', code: '' });
  const [visiblePath, setVisiblePath] = useState<string>();
  const [hasRequest, setRequest] = useState(false);
  const [, refresh] = useReducer((count: number) => count + 1, 0);

  const isTransformerReady = useServices().wasm.isReady('language server', 'transformer');

  usePartChanges();
  useEffect(() => settings.subscribe(() => refresh(undefined)), [settings]);

  const transform = async () => {
    const path = editor.path;
    const code = editor.code;

    if (path === undefined || code === undefined || path === MANIFEST_PATH) {
      onFailure('Open a script to transform it.');

      return;
    }

    setRequest(true);
    try {
      setOutput({ kind: 'transform', code: await builder.transform(code, await settings.read(path)) });
    } catch (error) {
      onFailure(builder.describeFailure(error, 'Transform'));
    } finally {
      setRequest(false);
    }
  };

  const build = async () => {
    setRequest(true);
    try {
      const manifestEntries = settings.current?.manifest.entries ?? [];
      const entries = manifestEntries.length === 0 ? [project.entry] : manifestEntries.map(toArchivePath);
      const result: BuildResult = await builder.build(project, entries, await settings.read(entries[0]!));
      const files = [...result.files, ...result.installer];

      setOutput({ kind: 'build', files });
      setVisiblePath(files[0]?.path);
    } catch (error) {
      onFailure(builder.describeFailure(error, 'Build'));
    } finally {
      setRequest(false);
    }
  };

  const visibleCode =
    output.kind === 'transform' ? output.code : (output.files.find((file) => file.path === visiblePath)?.code ?? '');

  const downloadBuild = () => {
    if (output.kind !== 'build') return;

    const archive = new Archive();

    for (const file of output.files) archive.add(toArchivePath(file.path), file.code);
    archive.download('build.zip');
  };

  const unavailabilityTitle = isTransformerReady ? undefined : 'Loading the transformer...';

  return (
    <section class="panel transform-panel">
      <header class="panel-header">
        <h2>Build</h2>
        <span class="transform-mode" title="build.mode in greybel.json">
          {settings.current?.manifest.build.mode}
        </span>
        <button
          type="button"
          class="transform"
          disabled={hasRequest || !isTransformerReady}
          title={unavailabilityTitle ?? 'Transform the open file without its imports'}
          onClick={() => void transform()}
        >
          Transform
        </button>
        <button
          type="button"
          class="build"
          disabled={hasRequest || !isTransformerReady}
          title={unavailabilityTitle ?? 'Build the entries of greybel.json, or the entry file, with their imports'}
          onClick={() => void build()}
        >
          Build
        </button>
        {output.kind === 'build' && (
          <select
            class="build-file"
            aria-label="Output file"
            value={visiblePath}
            onChange={(event) => setVisiblePath(event.currentTarget.value)}
          >
            {output.files.map((file) => (
              <option key={file.path} value={file.path}>
                {toArchivePath(file.path)}
              </option>
            ))}
          </select>
        )}
        <button
          type="button"
          disabled={visibleCode === ''}
          onClick={() => void navigator.clipboard.writeText(visibleCode)}
          title="Copy the code shown"
        >
          Copy
        </button>
        {output.kind === 'build' && (
          <button type="button" class="download-build" onClick={downloadBuild} title="Download the build as a ZIP file">
            Download
          </button>
        )}
        <button type="button" class="open-settings" onClick={() => editor.open(MANIFEST_PATH)}>
          greybel.json
        </button>
      </header>
      <textarea class="transform-result" readOnly value={visibleCode} spellcheck={false} />
    </section>
  );
}

import { useEffect, useRef, useState } from 'preact/hooks';

import type { ProjectEditor } from '../editor/view.js';
import { Archive } from '../files/archive.js';
import { LocalFolder } from '../files/local-folder.js';
import type { Project } from '../project.js';
import type { ProjectContent } from '../project/content.js';
import { useServices } from './services.js';

/** Delay before an edit of a local folder's project is stored in IndexedDB. */
const STORE_DELAY = 500;

export interface FolderControlsConfiguration {
  readonly project: Project;
  readonly editor: ProjectEditor | undefined;
  readonly folder: LocalFolder | undefined;
  /** Replaces the page's project with `content`, opened from `folder` or without one. */
  readonly onOpen: (content: ProjectContent, folder: LocalFolder | undefined) => void;
  readonly onNotice: (message: string) => void;
}

function describe(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}

function listPaths(paths: readonly string[]): string {
  return paths.length <= 5 ? paths.join(', ') : `${paths.slice(0, 5).join(', ')} and ${paths.length - 5} more`;
}

/**
 * Opening a local folder, saving the project back to it, and downloading the project as a ZIP file. Browsers
 * without folder access open a folder read-only through `<input webkitdirectory>`.
 */
export function FolderControls({ project, editor, folder, onOpen, onNotice }: FolderControlsConfiguration) {
  const { paths, folders } = useServices();
  const input = useRef<HTMLInputElement>(null);
  const [hasRequest, setRequest] = useState(false);

  useEffect(() => {
    if (folder === undefined) return;

    let timer: ReturnType<typeof setTimeout> | undefined;
    const unsubscribe = project.subscribe(() => {
      clearTimeout(timer);
      timer = setTimeout(() => void folder.store(project.content), STORE_DELAY);
    });

    return () => {
      clearTimeout(timer);
      unsubscribe();
    };
  }, [folder, project]);

  useEffect(() => {
    if (folder === undefined || editor === undefined) return;

    const reportedConflicts = new Set<string>();
    const reload = async () => {
      if (!(await folder.hasPermission())) return;

      const changes = await folder.findChanges(project);

      for (const [path, code] of changes.updates) {
        if (project.has(path)) editor.replace(path, code);
        else project.create(path, code);
      }

      const conflicts = changes.conflicts.filter((path) => !reportedConflicts.has(path));

      for (const path of conflicts) reportedConflicts.add(path);
      if (conflicts.length > 0) {
        onNotice(`${listPaths(conflicts)} changed on disk and in the editor. Save to disk overwrites them.`);
      }

      if (changes.deletions.length > 0) {
        onNotice(`${listPaths(changes.deletions)} were deleted on disk. Save to disk writes them again.`);
      }

      if (changes.updates.size === 0) return;

      await folder.store(project.content);
    };

    const onFocus = () => void reload().catch((error: unknown) => onNotice(describe(error)));

    window.addEventListener('focus', onFocus);

    return () => window.removeEventListener('focus', onFocus);
  }, [folder, editor, project]);

  const openFolder = async () => {
    if (!LocalFolder.isSupported) {
      input.current?.click();

      return;
    }

    setRequest(true);
    try {
      const selection = await LocalFolder.pick(folders, paths);

      if (selection === undefined) return;
      onOpen(await selection.read(), selection);
    } catch (error) {
      onNotice(describe(error));
    } finally {
      setRequest(false);
    }
  };

  const openFiles = async (files: FileList | null) => {
    if (files === null || files.length === 0) return;

    try {
      onOpen(await LocalFolder.readFiles(files, paths), undefined);
      onNotice('This browser opens folders read-only. Download the project to save it.');
    } catch (error) {
      onNotice(describe(error));
    }
  };

  const save = async () => {
    if (folder === undefined) return;

    setRequest(true);
    try {
      if (!(await folder.requestPermission())) {
        onNotice(`Greybel Editor may not write ${folder.name}.`);

        return;
      }

      const plan = await folder.planSave(project);

      if (plan.writes.length === 0 && plan.deletions.length === 0) {
        onNotice(`${folder.name} is up to date.`);

        return;
      }

      const warnings = [
        plan.conflicts.length > 0 ? `${listPaths(plan.conflicts)} changed on disk since it was read.` : '',
        plan.deletions.length > 0 ? `${listPaths(plan.deletions)} will be deleted from ${folder.name}.` : ''
      ].filter((warning) => warning !== '');

      if (warnings.length > 0 && !confirm(`${warnings.join('\n')}\n\nSave to disk?`)) return;
      await folder.save(project, plan);
      onNotice(`Saved ${plan.writes.length} file(s) to ${folder.name}.`);
    } catch (error) {
      onNotice(describe(error));
    } finally {
      setRequest(false);
    }
  };

  const download = () => {
    const archive = new Archive();

    for (const [path, code] of project.content.files) archive.add(path, code);
    archive.download(`${folder?.name ?? 'project'}.zip`);
  };

  return (
    <>
      <button
        type="button"
        class="open-folder"
        disabled={hasRequest}
        title={LocalFolder.isSupported ? 'Open a folder of this computer' : 'Open a folder of this computer read-only'}
        onClick={() => void openFolder()}
      >
        Open folder
      </button>
      {folder !== undefined && (
        <button
          type="button"
          class="save-to-disk"
          disabled={hasRequest}
          title={`Write the project to ${folder.name}`}
          onClick={() => void save()}
        >
          Save to disk
        </button>
      )}
      <button type="button" class="download-project" title="Download the project as a ZIP file" onClick={download}>
        Download
      </button>
      <input
        ref={input}
        type="file"
        class="folder-input"
        hidden
        // @ts-expect-error webkitdirectory isn't in Preact's attribute types.
        webkitdirectory=""
        multiple
        onChange={(event) => void openFiles(event.currentTarget.files)}
      />
    </>
  );
}

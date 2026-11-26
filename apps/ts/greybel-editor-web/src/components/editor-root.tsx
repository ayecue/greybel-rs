import { useState } from 'preact/hooks';

import type { LocalFolder } from '../files/local-folder.js';
import type { ProjectContent } from '../project/content.js';
import { App } from './app.js';
import { useServices } from './services.js';

interface OpenProject {
  readonly content: ProjectContent;
  readonly folder: LocalFolder | undefined;
  /** Distinguishes each opened project, so opening one starts a new `App`. */
  readonly generation: number;
}

export interface EditorRootConfiguration {
  readonly content: ProjectContent;
  readonly folder: LocalFolder | undefined;
}

export function EditorRoot({ content, folder }: EditorRootConfiguration) {
  const { storage, folders } = useServices();
  const [openProject, setOpenProject] = useState<OpenProject>({ content, folder, generation: 0 });

  const replace = (next: ProjectContent, nextFolder: LocalFolder | undefined) => {
    storage.unlink();
    storage.store(next);
    if (nextFolder === undefined) void folders.clear();
    setOpenProject((current) => ({ content: next, folder: nextFolder, generation: current.generation + 1 }));
  };

  return (
    <App key={openProject.generation} content={openProject.content} folder={openProject.folder} onOpen={replace} />
  );
}

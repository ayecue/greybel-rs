import { render } from 'preact';

import { EditorRoot } from './components/editor-root.js';
import { ServiceContext, type ServiceContainer } from './components/services.js';
import { ManifestHelp } from './editor/manifest-help.js';
import { FolderStore } from './files/folder-store.js';
import { LocalFolder } from './files/local-folder.js';
import { TooltipHighlighter } from './editor/tooltip/highlighter.js';
import schemaText from './greybel.schema.json?raw';
import { Layout } from './layout.js';
import type { JsonObject } from './project/json.js';
import { LanguageServerSettings } from './project/language-server-settings.js';
import { ProjectContent } from './project/content.js';
import { PathResolver } from './project/paths.js';
import { ProjectStorage } from './project/storage.js';
import { WatchList } from './runtime/watch-list.js';
import { PageDaemon } from './daemon.js';
import { WasmLoader } from './wasm.js';
import './editor.css';

const root = document.getElementById('editor-app');

if (root === null) throw new Error('The page has no #editor-app element.');

const schema = JSON.parse(schemaText) as JsonObject;
const paths = new PathResolver();
const wasm = new WasmLoader();
const services: ServiceContainer = {
  paths,
  storage: new ProjectStorage(location, localStorage, import.meta.env.EDITOR_SERVICE_URL || undefined, paths),
  folders: new FolderStore(),
  wasm,
  daemon: new PageDaemon(wasm),
  layout: new Layout(document.documentElement, localStorage),
  highlighter: new TooltipHighlighter(),
  manifestHelp: new ManifestHelp(schema),
  languageServerSettings: new LanguageServerSettings(schema),
  watches: new WatchList(localStorage)
};

/** The local folder opened before the reload with its project; a link's project replaces both. */
async function restoreFolder(): Promise<{ content: ProjectContent; folder: LocalFolder } | undefined> {
  if (services.storage.isLinked) {
    await services.folders.clear();

    return undefined;
  }

  const record = await services.folders.load();

  if (record === undefined) return undefined;

  return {
    content: new ProjectContent(record.entry, record.files),
    folder: LocalFolder.restore(record, services.folders, paths)
  };
}

const folderProject = await restoreFolder().catch((error: unknown) => {
  console.error('greybel-editor-web: the local folder', error);

  return undefined;
});

services.layout.restore();
render(
  <ServiceContext.Provider value={services}>
    <EditorRoot
      content={folderProject?.content ?? (await services.storage.loadInitial())}
      folder={folderProject?.folder}
    />
  </ServiceContext.Provider>,
  root
);

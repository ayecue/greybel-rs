import * as vscode from 'vscode';

/** Shared world server of every test file (root hooks): a port other than the default, and a short idle timeout. */
const WORLD_SETTINGS = { 'daemon.port': 41799, 'world.idleTimeout': 5 };

before(async () => {
  for (const [key, value] of Object.entries(WORLD_SETTINGS)) {
    await vscode.workspace.getConfiguration('greybel').update(key, value, vscode.ConfigurationTarget.Workspace);
  }
});

after(async () => {
  for (const key of Object.keys(WORLD_SETTINGS)) {
    await vscode.workspace.getConfiguration('greybel').update(key, undefined, vscode.ConfigurationTarget.Workspace);
  }
});

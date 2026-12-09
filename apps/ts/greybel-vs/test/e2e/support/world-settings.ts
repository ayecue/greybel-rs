import * as vscode from 'vscode';

/** Each checkout and its WebAssembly run use separate daemon ports. */
const DAEMON_PORT = typeof process === 'undefined' ? 41799 : Number(process.env.GREYBEL_TEST_DAEMON_PORT ?? 41799);
const WORLD_SETTINGS = { 'daemon.port': DAEMON_PORT, 'world.idleTimeout': 5 };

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

// A daemon running from dist/bin is shut down first, so the next run starts the new programs instead of the old ones.
const { execFileSync } = require('node:child_process');
const { chmodSync, copyFileSync, mkdirSync, rmSync } = require('node:fs');
const { join, resolve } = require('node:path');

const RUST_WORKSPACE = resolve(__dirname, '../../../rs');
const TARGET = process.env.CARGO_TARGET_DIR ?? resolve(__dirname, '../../../../target');
const OUTPUT = resolve(__dirname, '../dist/bin');
const SUFFIX = process.platform === 'win32' ? '.exe' : '';
const PROGRAMS = {
  'greybel-cli': 'greybel',
  'greybel-daemon': 'greybel-daemon',
  'greybel-runtime-stdio': 'greybel-runtime',
  'greybel-builder-stdio': 'greybel-builder',
  'greyhack-world-server': 'greyhack-world-server',
  'greybel-lsp-stdio': 'greybel-lsp'
};

const SHUTDOWN_TIMEOUT = 10_000;

/** Clients start the daemon by its absolute path, which identifies it here. */
function findDaemonProcesses() {
  const daemon = join(OUTPUT, `greybel-daemon${SUFFIX}`);
  const processes =
    process.platform === 'win32'
      ? JSON.parse(
          execFileSync(
            'powershell',
            [
              '-NoProfile',
              '-Command',
              'Get-CimInstance Win32_Process | Select-Object ProcessId,CommandLine | ConvertTo-Json -Compress'
            ],
            { encoding: 'utf8' }
          ) || '[]'
        ).map((entry) => ({ pid: entry.ProcessId, commandLine: entry.CommandLine ?? '' }))
      : execFileSync('ps', ['-axww', '-o', 'pid=,args='], { encoding: 'utf8' })
          .split('\n')
          .map((line) => line.trim().match(/^(\d+)\s+(.*)$/))
          .filter((match) => match !== null)
          .map(([, pid, commandLine]) => ({ pid: Number(pid), commandLine }));

  // Windows paths ignore case, and VS Code names the extension's folder with a lowercase drive letter.
  const toComparable = (path) => (process.platform === 'win32' ? path.toLowerCase() : path);
  const program = toComparable(daemon);

  return processes
    .map(({ pid, commandLine }) => ({ pid, commandLine: commandLine.replaceAll('"', '') }))
    .filter(({ commandLine }) => {
      const comparable = toComparable(commandLine);

      return comparable === program || comparable.startsWith(`${program} `);
    })
    .map(({ pid, commandLine }) => ({ pid, arguments: commandLine.slice(daemon.length) }));
}

function isRunning(pid) {
  try {
    process.kill(pid, 0);

    return true;
  } catch {
    return false;
  }
}

/** Windows keeps a program's file locked until its process ends, which is after the daemon closes its connections. */
async function waitForExit(pid) {
  const end = Date.now() + SHUTDOWN_TIMEOUT;

  while (isRunning(pid)) {
    if (Date.now() > end) throw new Error(`it didn't end within ${SHUTDOWN_TIMEOUT} ms`);
    await new Promise((resolve) => setTimeout(resolve, 100));
  }
}

/** Every daemon version implements the daemon-host protocol. */
async function stopDaemons() {
  const daemons = findDaemonProcesses();

  if (daemons.length === 0) return;

  const { DaemonAccess, DaemonHost } = await import('greybel-daemon-client');

  for (const { pid, arguments: daemonArguments } of daemons) {
    // An option's value runs to the next option, as a token file in a folder such as "Application Support" has spaces.
    const value = (name) => daemonArguments.match(new RegExp(` ${name} (.+?)(?= --|$)`))?.[1];
    const port = Number(value('--port') ?? DaemonAccess.DEFAULT_PORT);
    const tokenFile = value('--token-file');
    const access = tokenFile === undefined ? DaemonAccess.createForPort(port) : new DaemonAccess(port, tokenFile);

    try {
      const host = await DaemonHost.open(access);
      let timer;

      host.shutdown();
      const isClosed = await Promise.race([
        host.channel.closeEvent.then(() => true),
        new Promise((resolve) => {
          timer = setTimeout(() => resolve(false), SHUTDOWN_TIMEOUT);
        })
      ]);
      clearTimeout(timer);
      host.close();

      if (!isClosed) throw new Error(`it didn't close the connection within ${SHUTDOWN_TIMEOUT} ms`);
      await waitForExit(pid);

      console.log(`Shut down the daemon ${pid} on port ${port}, which ran from dist/bin.`);
    } catch (error) {
      console.warn(`The daemon ${pid} on port ${port} couldn't be shut down (${error.message}); terminating it.`);
      process.kill(pid);
      await waitForExit(pid);
    }
  }
}

async function buildBinaries({ debug = false } = {}) {
  execFileSync(
    'cargo',
    [
      'build',
      '--locked',
      ...(debug ? [] : ['--release']),
      ...Object.keys(PROGRAMS).flatMap((name) => ['--package', name])
    ],
    { cwd: RUST_WORKSPACE, stdio: 'inherit' }
  );

  await stopDaemons();
  // Windows releases an ended program's files with a delay, and virus scanners open new executables.
  rmSync(OUTPUT, { recursive: true, force: true, maxRetries: 20, retryDelay: 250 });
  mkdirSync(OUTPUT, { recursive: true });

  for (const program of Object.values(PROGRAMS)) {
    const file = `${program}${SUFFIX}`;

    copyFileSync(join(TARGET, debug ? 'debug' : 'release', file), join(OUTPUT, file));
    chmodSync(join(OUTPUT, file), 0o755);
  }
}

module.exports = { buildBinaries };

if (require.main === module) {
  buildBinaries({ debug: process.argv.slice(2).includes('--debug') }).catch((error) => {
    console.error(error);
    process.exit(1);
  });
}

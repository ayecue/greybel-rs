// Builds the toolchain's programs into dist/bin for development builds and tests of the desktop extension: greybel
// (with greyhack-setup without its window), greybel-daemon, greybel-runtime, greybel-builder, greyhack-world-server and
// greybel-lsp. Published packages carry no dist/bin; they use the greybel version of the toolchain store. `--debug`
// builds them without optimizations, for tests. A daemon running from dist/bin is shut down first, which stops its
// world servers and other tasks, so the next run starts the new programs instead of talking to the old ones.
const { execFileSync } = require('node:child_process');
const { chmodSync, copyFileSync, mkdirSync, rmSync } = require('node:fs');
const { join, resolve } = require('node:path');

const RUST_WORKSPACE = resolve(__dirname, '../../../rs');
const TARGET = process.env.CARGO_TARGET_DIR ?? resolve(__dirname, '../../../../target');
const OUTPUT = resolve(__dirname, '../dist/bin');
const SUFFIX = process.platform === 'win32' ? '.exe' : '';
/** The toolchain's programs by package. */
const PROGRAMS = {
  'greybel-cli': 'greybel',
  'greybel-daemon': 'greybel-daemon',
  'greybel-runtime-stdio': 'greybel-runtime',
  'greybel-builder-stdio': 'greybel-builder',
  'greyhack-world-server': 'greyhack-world-server',
  'greybel-lsp-stdio': 'greybel-lsp'
};

/** Time a daemon has to close the connection after its shutdown request. */
const SHUTDOWN_TIMEOUT = 10_000;

/** The daemon processes running from dist/bin, which clients start by its absolute path, with their arguments. */
function runningDaemons() {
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

  return processes
    .map(({ pid, commandLine }) => ({ pid, commandLine: commandLine.replaceAll('"', '') }))
    .filter(({ commandLine }) => commandLine === daemon || commandLine.startsWith(`${daemon} `))
    .map(({ pid, commandLine }) => ({ pid, arguments: commandLine.slice(daemon.length) }));
}

/**
 * Shuts down each daemon running from dist/bin over the daemon-host protocol, which every daemon version speaks, and
 * waits until it closed the connection, which it does when it ends.
 */
async function stopRunningDaemons() {
  const daemons = runningDaemons();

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

      console.log(`Shut down the daemon ${pid} on port ${port}, which ran from dist/bin.`);
    } catch (error) {
      console.warn(`The daemon ${pid} on port ${port} couldn't be shut down (${error.message}); terminating it.`);
      process.kill(pid);
    }
  }
}

/** Replaces dist/bin with the toolchain's programs for this machine. */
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

  await stopRunningDaemons();
  rmSync(OUTPUT, { recursive: true, force: true });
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

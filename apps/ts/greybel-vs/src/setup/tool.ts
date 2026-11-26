import { spawn } from 'child_process';
import { createInterface } from 'readline';

import { JsonReader } from 'typecast-json';

import type { GreybelProgram } from '../launcher/greybel-program';
import { SetupEvent, type StatusReport } from './setup.generated';

/** Runs `greybel setup` with `--json`. */
export class SetupTool {
  readonly #program: GreybelProgram;

  constructor(program: GreybelProgram) {
    this.#program = program;
  }

  /** The status of the game in `folder`, or of the one greyhack-setup finds. */
  status(folder?: string): Promise<StatusReport> {
    return this.run(['status'], folder, () => {});
  }

  /**
   * Runs `args` for the game in `folder` without confirmation requests, reporting each step to `progress`; resolves
   * with the status afterwards.
   */
  run(args: readonly string[], folder: string | undefined, progress: (message: string) => void): Promise<StatusReport> {
    const child = spawn(
      this.#program.path,
      ['setup', ...args, '--json', '--yes', ...(folder === undefined ? [] : ['--game', folder])],
      { stdio: ['ignore', 'pipe', 'pipe'] }
    );
    let report: StatusReport | undefined;
    let failure: string | undefined;
    let errorOutput = '';

    child.stderr.on('data', (chunk: Buffer) => (errorOutput += chunk.toString()));
    createInterface({ input: child.stdout }).on('line', (line) => {
      if (!line.startsWith('{')) {
        errorOutput += `${line}\n`;

        return;
      }

      const event = SetupEvent.readJson(JsonReader.parse(line));

      if (event instanceof SetupEvent.Progress) progress(event.message);
      else if (event instanceof SetupEvent.Error) failure = event.message;
      else if (event instanceof SetupEvent.Status || event instanceof SetupEvent.Done) report = event.value;
    });

    return new Promise((resolve, reject) => {
      child.on('error', reject);
      child.on('close', (code) => {
        if (report === undefined || code !== 0) {
          reject(new Error(failure ?? (errorOutput.trim() || `greybel setup exited with code ${code}`)));

          return;
        }

        resolve(report);
      });
    });
  }
}

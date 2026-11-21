import type { SetupState } from '../messages';
import { SetupPlan, type BepInExChoice, type HookChoice, type SetupForm } from '../plan';
import type { StatusReport } from '../tool';
import { Note, Option, Pane, PathLabel } from './controls';
import type { SetupChannel } from './setup-channel';

interface ChoiceCardInput {
  report: StatusReport;
  form: SetupForm;
  isDisabled: boolean;
  onChange: (form: SetupForm) => void;
}

export function BepInExCard({
  report,
  form,
  isDisabled,
  onChange,
  platform,
  channel
}: ChoiceCardInput & { platform: string; channel: SetupChannel }) {
  const { status } = report;
  const select = (bepinex: BepInExChoice) => onChange({ ...form, bepinex });
  const zip = form.bepinex.kind === 'zip' ? form.bepinex.file : null;

  return (
    <Pane title="BepInEx">
      {status.bepinex === null ? null : (
        <Option
          group="bepinex"
          label="Keep the installed BepInEx"
          isSelected={form.bepinex.kind === 'retain'}
          isDisabled={isDisabled}
          onSelect={() => select({ kind: 'retain' })}
        />
      )}
      {report.bepinexReleases.map((release) => (
        <Option
          key={release.major}
          group="bepinex"
          label={`Install BepInEx ${release.major} (${release.version}, ${release.major === 5 ? 'recommended' : 'beta'})`}
          isSelected={form.bepinex.kind === 'install' && form.bepinex.major === release.major}
          isDisabled={isDisabled}
          onSelect={() => select({ kind: 'install', major: release.major as 5 | 6 })}
        />
      ))}
      {form.bepinex.kind === 'install' && form.bepinex.major === 6 && platform === 'darwin' ? (
        <Note>On Apple Silicon Macs, Grey Hack then runs under Rosetta: BepInEx 6 for macOS supports Intel only.</Note>
      ) : null}
      <Option
        group="bepinex"
        label="Install from a zip file"
        isSelected={form.bepinex.kind === 'zip'}
        isDisabled={isDisabled}
        onSelect={() => select({ kind: 'zip', file: zip })}
      >
        <button
          class="secondary small"
          disabled={isDisabled}
          onClick={() => channel.post({ type: 'chooseFile', target: 'bepinexZip' })}
        >
          Choose file…
        </button>
        {zip === null ? null : <PathLabel path={zip} />}
      </Option>
      {status.bepinex === null ? null : (
        <Option
          group="bepinex"
          label="Remove BepInEx"
          isSelected={form.bepinex.kind === 'remove'}
          isDisabled={isDisabled}
          onSelect={() => select({ kind: 'remove' })}
        />
      )}
      {status.bepinex === null ? null : (
        <Note>Installing or removing BepInEx doesn't change its plugins and settings.</Note>
      )}
    </Pane>
  );
}

export function HookCard({
  report,
  form,
  isDisabled,
  onChange,
  isPortInUse,
  channel
}: ChoiceCardInput & { isPortInUse: boolean; channel: SetupChannel }) {
  const { status } = report;
  const select = (hook: HookChoice) => onChange({ ...form, hook });
  const file = form.hook.kind === 'file' ? form.hook.file : null;

  return (
    <Pane title="Message hook">
      {status.hook === null ? null : (
        <Option
          group="hook"
          label="Keep the installed message hook"
          isSelected={form.hook.kind === 'retain'}
          isDisabled={isDisabled}
          onSelect={() => select({ kind: 'retain' })}
        />
      )}
      <Option
        group="hook"
        label={`Download ${report.hookRelease}`}
        isSelected={form.hook.kind === 'release'}
        isDisabled={isDisabled}
        onSelect={() => select({ kind: 'release' })}
      />
      <Option
        group="hook"
        label="Install from a file"
        isSelected={form.hook.kind === 'file'}
        isDisabled={isDisabled}
        onSelect={() => select({ kind: 'file', file })}
      >
        <button
          class="secondary small"
          disabled={isDisabled}
          onClick={() => channel.post({ type: 'chooseFile', target: 'hookAssembly' })}
        >
          Choose file…
        </button>
        {file === null ? null : <PathLabel path={file} />}
      </Option>
      {status.hook === null ? null : (
        <Option
          group="hook"
          label="Remove the message hook"
          isSelected={form.hook.kind === 'remove'}
          isDisabled={isDisabled}
          onSelect={() => select({ kind: 'remove' })}
        />
      )}
      <div class="port">
        <label for="port">Port</label>
        <input
          id="port"
          type="text"
          inputMode="numeric"
          value={form.port}
          disabled={isDisabled}
          onInput={(event) => onChange({ ...form, port: event.currentTarget.value })}
        />
        <span class="note">The message hook listens on it; applying also sets greybel.createIngame.port.</span>
      </div>
      {isPortInUse ? <p class="warning">Port {form.port.trim()} is already used on this computer.</p> : null}
    </Pane>
  );
}

export function SteamLibraryCard({
  state,
  form,
  isDisabled,
  onChange
}: Omit<ChoiceCardInput, 'report'> & { state: SetupState }) {
  const file = state.report?.status.duplicateSteamApi;

  if (file == null) return null;

  return (
    <Pane title="Steam library">
      <label class="option">
        <input
          type="checkbox"
          checked={form.removeSteamApi}
          disabled={isDisabled}
          onChange={(event) => onChange({ ...form, removeSteamApi: event.currentTarget.checked })}
        />
        Remove the duplicate libsteam_api.dylib
      </label>
      <Note>{file} crashes Grey Hack under BepInEx, because Steam's library is then found twice.</Note>
    </Pane>
  );
}

/** The port of `form` to check for another program, when it is valid and not the game's port. */
export function getPortToCheck(report: StatusReport | null, form: SetupForm | null): number | null {
  if (report === null || form === null) return null;

  const port = SetupPlan.parsePort(form.port);

  return port !== null && port !== (report.status.port ?? SetupPlan.DEFAULT_PORT) ? port : null;
}

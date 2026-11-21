import type { SetupState } from '../messages';
import { SetupPlan } from '../plan';
import { Icon, IconButton, Pane, PathLabel } from './controls';
import type { SetupChannel } from './setup-channel';

export function GameCard({ state, channel }: { state: SetupState; channel: SetupChannel }) {
  const status = state.report?.status;
  const actions = (
    <>
      <IconButton icon="search" label="Search for Grey Hack again" onClick={() => channel.post({ type: 'locate' })} />
      <IconButton
        icon="folder-opened"
        label="Choose the game's folder…"
        onClick={() => channel.post({ type: 'chooseFolder' })}
      />
    </>
  );

  return (
    <Pane title="Game" actions={actions}>
      <dl class="status">
        <dt>Folder</dt>
        <dd>{status === undefined ? 'Not found' : <PathLabel path={status.folder} />}</dd>
        {status === undefined ? null : (
          <>
            <dt>BepInEx</dt>
            <dd>
              {status.bepinex === null
                ? 'Not installed'
                : `BepInEx ${status.bepinex.major}${status.bepinex.version === '' ? '' : ` (${status.bepinex.version})`}`}
            </dd>
            <dt>Message hook</dt>
            <dd>
              {status.hook === null
                ? 'Not installed'
                : `${status.hook}${status.hookVersion === null ? '' : ` ${status.hookVersion}`}`}
            </dd>
            <dt>Port</dt>
            <dd>{status.port ?? `${SetupPlan.DEFAULT_PORT} (default)`}</dd>
          </>
        )}
      </dl>
      {state.locateFailure === null ? null : <p class="failure">{state.locateFailure}</p>}
      {state.report === null ? null : (
        <p class="readiness">
          {status?.readiness.kind === 'ready' ? <Icon name="pass-filled" /> : <Icon name="warning" />}
          {state.report.readinessText}
        </p>
      )}
      {status?.launchOption == null ? null : (
        <>
          <p>Start the game from Steam with this launch option (Properties, Launch Options):</p>
          <div class="launch-option">
            <code>{status.launchOption}</code>
            <IconButton
              icon="copy"
              label="Copy the launch option"
              onClick={() => channel.post({ type: 'copy', text: status.launchOption ?? '' })}
            />
          </div>
        </>
      )}
    </Pane>
  );
}

import type { SetupState } from '../messages';
import { SetupPlan } from '../plan';
import { Card, PathLabel } from './controls';
import type { PageChannel } from './page-channel';

/** The game's folder and status, with the readiness and Steam's launch option. */
export function GameCard({ state, channel }: { state: SetupState; channel: PageChannel }) {
  const status = state.report?.status;
  const controls = (
    <>
      <button class="secondary" onClick={() => channel.post({ type: 'locate' })}>
        Search again
      </button>
      <button class="secondary" onClick={() => channel.post({ type: 'chooseFolder' })}>
        Choose folder…
      </button>
    </>
  );

  return (
    <Card title="Game" controls={controls}>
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
        <p class={status?.readiness.kind === 'ready' ? 'readiness success' : 'readiness warning'}>
          {state.report.readinessText}
        </p>
      )}
      {status?.launchOption == null ? null : (
        <>
          <p>Start the game from Steam with this launch option (Properties, Launch Options):</p>
          <div class="launch-option">
            <code>{status.launchOption}</code>
            <button
              class="secondary small"
              onClick={() => channel.post({ type: 'copy', text: status.launchOption ?? '' })}
            >
              Copy
            </button>
          </div>
        </>
      )}
    </Card>
  );
}

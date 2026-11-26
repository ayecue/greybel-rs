import { useMemo } from 'preact/hooks';

import { StatusReportText } from '../../setup/report-text';
import { Readiness } from '../../setup/setup.generated';
import { IconButton, Pane } from '../../setup/webview/controls';
import type { GameSession, GameState } from '../messages';
import type { ControlCenterChannel } from './channel';
import { ListRow } from './list-row';
import type { PaneToggle } from './pane-state';

function SessionRow({ game }: { game: GameState }) {
  const { session } = game;

  if (session === null) {
    return (
      <ListRow
        icon="debug-disconnect"
        iconClass="muted"
        label="Game not running"
        description={`port ${game.port}`}
        title={game.sessionFailure ?? `The message hook doesn't respond on port ${game.port}.`}
      />
    );
  }

  return <ActiveSessionRow session={session} port={game.port} />;
}

function ActiveSessionRow({ session, port }: { session: GameSession; port: number }) {
  const kind = session.isSinglePlayer ? 'Single-player' : 'Multiplayer';
  const isCurrent = session.hookVersion === session.targetHookVersion;

  return (
    <>
      <ListRow
        icon={session.hasPlayer ? 'pass-filled' : 'warning'}
        iconClass={session.hasPlayer ? 'success' : 'warning'}
        label={session.hasPlayer ? `${kind} session` : 'No session loaded'}
        description={`Grey Hack ${session.gameVersion}`}
      />
      <ListRow
        icon={isCurrent ? 'plug' : 'warning'}
        iconClass={isCurrent ? undefined : 'warning'}
        label={`Message hook ${session.hookVersion}`}
        description={`port ${port}`}
        title={isCurrent ? undefined : `This Greybel uses message hook ${session.targetHookVersion}.`}
        details={
          isCurrent ? null : (
            <div class="row-detail warning">This Greybel uses message hook {session.targetHookVersion}.</div>
          )
        }
      />
    </>
  );
}

function InstallRows({ game }: { game: GameState }) {
  const install = useMemo(
    () => (game.installText === null ? null : StatusReportText.read(game.installText)),
    [game.installText]
  );

  if (install === null) {
    return (
      <ListRow
        icon={game.installFailure === null ? 'search' : 'error'}
        iconClass={game.installFailure === null ? 'muted' : 'failure'}
        label={game.installFailure === null ? 'Searching for Grey Hack…' : "Grey Hack wasn't found"}
        title={game.installFailure ?? undefined}
      />
    );
  }

  const { status } = install;
  const isReady = status.readiness instanceof Readiness.Ready;

  return (
    <>
      <ListRow
        icon={isReady ? 'pass-filled' : 'warning'}
        iconClass={isReady ? 'success' : 'warning'}
        label={isReady ? 'Installed' : 'Setup incomplete'}
        description={status.folder}
        title={`${install.readinessText}\n${status.folder}`}
        details={isReady ? null : <div class="row-detail">{install.readinessText}</div>}
      />
      <ListRow
        icon="package"
        label="BepInEx"
        description={status.bepinex === null ? 'not installed' : `${status.bepinex.major} (${status.bepinex.version})`}
      />
      <ListRow
        icon="extensions"
        label="Message hook plugin"
        description={
          status.hook === null
            ? 'not installed'
            : `${status.hookVersion ?? status.hook}${status.port === null ? '' : ` · port ${status.port}`}`
        }
      />
    </>
  );
}

/** Grey Hack installation, current game session and setup controls. */
export function GameSection({
  game,
  unavailability,
  channel,
  toggle,
  onSetup
}: {
  game: GameState | null;
  unavailability: string | null;
  channel: ControlCenterChannel;
  toggle: PaneToggle;
  onSetup: () => void;
}) {
  if (game === null) {
    return (
      <Pane title="Grey Hack" {...toggle}>
        <p class="empty">{unavailability ?? 'Grey Hack is out of reach here.'}</p>
      </Pane>
    );
  }

  return (
    <Pane
      title="Grey Hack"
      {...toggle}
      actions={
        <IconButton
          icon="refresh"
          label="Refresh"
          isDisabled={game.isCheckActive}
          isSpinning={game.isCheckActive}
          onClick={() => channel.post({ type: 'refresh' })}
        />
      }
    >
      <ul class="rows">
        <SessionRow game={game} />
        <InstallRows game={game} />
      </ul>
      <div class="pane-buttons">
        <button class="wide" onClick={onSetup}>
          Set Up or Update Grey Hack…
        </button>
      </div>
    </Pane>
  );
}

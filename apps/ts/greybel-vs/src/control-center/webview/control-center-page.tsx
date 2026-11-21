import { useEffect, useMemo, useState } from 'preact/hooks';

import { SetupPage } from '../../setup/webview/setup-page';
import type { ControlCenterState } from '../messages';
import { ActionsSection } from './actions-section';
import type { ControlCenterChannel } from './channel';
import { GameSection } from './game-section';
import { JobsSection } from './jobs-section';
import type { PaneToggle } from './pane-state';
import { WorldSection } from './world-section';

/** Jobs, Grey Hack, the simulated world and actions; the setup replaces them while it is open. */
export function ControlCenterPage({ channel }: { channel: ControlCenterChannel }) {
  const [state, setState] = useState<ControlCenterState | null>(null);
  const [isSetupOpen, setIsSetupOpen] = useState(false);
  const [collapsedPanes, setCollapsedPanes] = useState(() => new Set(channel.viewState.collapsedPanes));
  const setupChannel = useMemo(() => channel.createSetupChannel(), [channel]);

  useEffect(
    () =>
      channel.listen((event) => {
        if (event.type === 'state') setState(event.state);
        else if (event.type === 'openSetup') setIsSetupOpen(true);
      }),
    [channel]
  );

  useEffect(() => channel.post({ type: 'ready' }), [channel]);

  const toggle = (pane: string): PaneToggle => ({
    isCollapsed: collapsedPanes.has(pane),
    onToggle: () => {
      const next = new Set(collapsedPanes);

      if (!next.delete(pane)) next.add(pane);
      setCollapsedPanes(next);
      channel.viewState = { collapsedPanes: [...next] };
    }
  });

  if (isSetupOpen) return <SetupPage channel={setupChannel} onClose={() => setIsSetupOpen(false)} />;

  if (state === null) return <p class="empty">Loading…</p>;

  return (
    <div class="control-center">
      <JobsSection jobs={state.jobs} channel={channel} toggle={toggle('jobs')} />
      <GameSection
        game={state.game}
        unavailability={state.gameUnavailability}
        channel={channel}
        toggle={toggle('game')}
        onSetup={() => setIsSetupOpen(true)}
      />
      <WorldSection world={state.world} channel={channel} toggle={toggle('world')} />
      <ActionsSection actions={state.actions} channel={channel} toggle={toggle('actions')} />
    </div>
  );
}

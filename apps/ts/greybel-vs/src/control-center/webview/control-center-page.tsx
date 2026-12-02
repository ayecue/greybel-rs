import { useEffect, useMemo, useState } from 'preact/hooks';

import { SetupPage } from '../../setup/webview/setup-page';
import type { ControlCenterState } from '../messages';
import { ActionsSection } from './actions-section';
import type { ControlCenterChannel } from './channel';
import { GameSection } from './game-section';
import { JobsSection } from './jobs-section';
import type { PaneToggle } from './pane-state';
import { ProfileSection } from './profile-section';
import { WorldSection } from './world-section';

export function ControlCenterPage({ channel }: { channel: ControlCenterChannel }) {
  const [state, setState] = useState<ControlCenterState | null>(null);
  const [isSetupOpen, setIsSetupOpen] = useState(false);
  const [selectedProfileId, setSelectedProfileId] = useState<number | null>(null);
  const [collapsedPanes, setCollapsedPanes] = useState(() => new Set(channel.viewState.collapsedPanes));
  const setupChannel = useMemo(() => channel.createSetupChannel(), [channel]);

  function showProfile(id: number): void {
    setSelectedProfileId(id);
    setCollapsedPanes((current) => {
      const next = new Set(current);

      next.delete('profile');
      channel.viewState = { collapsedPanes: [...next] };

      return next;
    });
  }

  useEffect(
    () =>
      channel.listen((event) => {
        if (event.type === 'state') setState(event.state);
        else if (event.type === 'openSetup') setIsSetupOpen(true);
        else if (event.type === 'showProfile') showProfile(event.id);
      }),
    [channel]
  );

  useEffect(() => channel.post({ type: 'ready' }), [channel]);

  const toggle = (pane: string): PaneToggle => ({
    hasCollapsedBody: collapsedPanes.has(pane),
    onToggle: () => {
      const nextCollapsedPanes = new Set(collapsedPanes);

      if (!nextCollapsedPanes.delete(pane)) nextCollapsedPanes.add(pane);
      setCollapsedPanes(nextCollapsedPanes);
      channel.viewState = { collapsedPanes: [...nextCollapsedPanes] };
    }
  });

  if (isSetupOpen) return <SetupPage channel={setupChannel} onClose={() => setIsSetupOpen(false)} />;

  if (state === null) return <p class="empty">Loading...</p>;

  return (
    <div class="control-center">
      <JobsSection jobs={state.jobs} channel={channel} toggle={toggle('jobs')} onShowProfile={showProfile} />
      <ProfileSection
        jobs={state.jobs}
        selectedId={selectedProfileId}
        channel={channel}
        toggle={toggle('profile')}
        onSelect={setSelectedProfileId}
      />
      <GameSection
        game={state.game}
        unavailability={state.gameUnavailability}
        channel={channel}
        toggle={toggle('game')}
        onSetup={() => setIsSetupOpen(true)}
      />
      <WorldSection world={state.world} savedWorlds={state.savedWorlds} channel={channel} toggle={toggle('world')} />
      <ActionsSection actions={state.actions} channel={channel} toggle={toggle('actions')} />
    </div>
  );
}

import type { WorldDescription } from '../../launcher';
import { IconButton, Pane } from '../../setup/webview/controls';
import type { ControlCenterChannel } from './channel';
import { ListRow } from './list-row';
import type { PaneToggle } from './pane-state';

const WORLD_KINDS: Record<WorldDescription['kind'], { readonly label: string; readonly icon: string }> = {
  shared: { label: 'Daemon world server', icon: 'server-environment' },
  memory: { label: 'In-memory world', icon: 'circuit-board' }
};

function describe(world: WorldDescription): string {
  switch (world.kind) {
    case 'shared':
      return `port ${world.port} · saved`;
    case 'memory':
      return "this window's, not saved";
  }
}

/** The simulated world the window's programs last ran in. */
export function WorldSection({
  world,
  channel,
  toggle
}: {
  world: WorldDescription | null;
  channel: ControlCenterChannel;
  toggle: PaneToggle;
}) {
  return (
    <Pane
      title="Simulated World"
      {...toggle}
      actions={
        <IconButton
          icon="discard"
          label="Reset the world"
          onClick={() => channel.post({ type: 'run', command: 'greybel.resetWorld' })}
        />
      }
    >
      {world === null ? (
        <p class="empty">A program run in the mock environment starts or joins a world.</p>
      ) : (
        <ul class="rows">
          <ListRow
            icon={WORLD_KINDS[world.kind].icon}
            label={WORLD_KINDS[world.kind].label}
            description={describe(world)}
          />
          <ListRow icon="symbol-key" label="Seed" description={world.seed} />
        </ul>
      )}
    </Pane>
  );
}

import type { WorldDescription } from '../../daemon/world';
import type { WorldStorageEntry } from '../messages';
import { IconButton, Pane } from '../../setup/webview/controls';
import type { ControlCenterChannel } from './channel';
import { ListRow } from './list-row';
import type { PaneToggle } from './pane-state';
import { WorldSize } from './world-size';

const WORLD_KINDS: Record<WorldDescription['kind'], { readonly label: string; readonly icon: string }> = {
  shared: { label: 'Daemon world server', icon: 'server-environment' },
  memory: { label: 'In-memory world', icon: 'circuit-board' }
};

export function WorldSection({
  world,
  worldEntries,
  channel,
  toggle
}: {
  world: WorldDescription | null;
  worldEntries: readonly WorldStorageEntry[] | null;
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
            description={world.kind === 'shared' ? `port ${world.port} · saved` : "this window's, not saved"}
          />
          <ListRow icon="symbol-key" label="Seed" description={world.seed} />
        </ul>
      )}
      {worldEntries === null ? null : (
        <>
          <h3>Saved worlds</h3>
          {worldEntries.length === 0 ? (
            <p class="empty">No saved worlds.</p>
          ) : (
            <ul class="rows" aria-label="Saved worlds">
              {worldEntries.map((entry) => (
                <ListRow
                  key={entry.seed}
                  icon="database"
                  label={entry.seed}
                  description={`${entry.isRunning ? 'running · ' : ''}${new WorldSize(entry.size).format()} · last used ${new Date(entry.lastUsed * 1000).toLocaleString()}${entry.isReadable ? '' : ' · incompatible format'}`}
                  actions={
                    <IconButton
                      icon="trash"
                      label={`Delete saved world ${entry.seed}`}
                      onClick={() =>
                        channel.post({ type: 'deleteWorld', seed: entry.seed, isRunning: entry.isRunning })
                      }
                    />
                  }
                />
              ))}
            </ul>
          )}
        </>
      )}
    </Pane>
  );
}

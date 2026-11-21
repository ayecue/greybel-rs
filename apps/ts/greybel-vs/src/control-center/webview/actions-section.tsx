import { Pane } from '../../setup/webview/controls';
import type { ActionCommand } from '../messages';
import type { ControlCenterChannel } from './channel';
import { ListRow } from './list-row';
import type { PaneToggle } from './pane-state';

const ACTIONS: Partial<Record<ActionCommand, { readonly label: string; readonly icon: string }>> = {
  'greybel.buildRootFile': { label: 'Build', icon: 'tools' },
  'greybel.import': { label: 'Import into Grey Hack', icon: 'cloud-upload' },
  'greybel.debug.runRootFile': { label: 'Run', icon: 'play' },
  'greybel.debug.debugRootFile': { label: 'Debug', icon: 'debug-alt' },
  'greybel.api': { label: 'API Reference', icon: 'book' },
  'greybel.preview': { label: 'Output Preview', icon: 'open-preview' },
  'greybel.share': { label: 'Share', icon: 'link-external' },
  'greybel.selectProfile': { label: 'Select Profile', icon: 'settings' },
  'greybel.createManifest': { label: 'Create greybel.json', icon: 'new-file' }
};

/** The extension's commands as rows; Reset the world is in the Simulated World pane. */
export function ActionsSection({
  actions,
  channel,
  toggle
}: {
  actions: readonly ActionCommand[];
  channel: ControlCenterChannel;
  toggle: PaneToggle;
}) {
  return (
    <Pane title="Actions" {...toggle}>
      <ul class="rows">
        {actions.map((command) => {
          const action = ACTIONS[command];

          return action === undefined ? null : (
            <ListRow
              key={command}
              icon={action.icon}
              label={action.label}
              onClick={() => channel.post({ type: 'run', command })}
            />
          );
        })}
      </ul>
    </Pane>
  );
}

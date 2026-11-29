import { ProfileTable } from 'greybel-runtime';
import { useState } from 'preact/hooks';

import type { JobFunctionProfile, JobRecord } from '../../jobs/job';
import { Pane } from '../../setup/webview/controls';
import type { ControlCenterChannel } from './channel';
import type { PaneToggle } from './pane-state';

export function ProfileSection({
  jobs,
  selectedId,
  channel,
  toggle,
  onSelect
}: {
  jobs: readonly JobRecord[];
  selectedId: number | null;
  channel: ControlCenterChannel;
  toggle: PaneToggle;
  onSelect: (id: number) => void;
}) {
  const [table, setTable] = useState(() => new ProfileTable<JobFunctionProfile>());
  const profiles = jobs.filter((job) => job.profile !== undefined);
  const job = profiles.find((item) => item.id === selectedId) ?? profiles[0];
  const functions = job?.profile === undefined ? [] : table.sortFunctions(job.profile.functions);

  return (
    <Pane title="Profile" {...toggle}>
      {job?.profile === undefined ? (
        <p class="empty">Profiled runs appear here.</p>
      ) : (
        <div class="profile-content">
          <div class="profile-run">
            <select
              aria-label="Profiled run"
              value={job.id}
              onChange={(event) => onSelect(Number(event.currentTarget.value))}
            >
              {profiles.map((item) => (
                <option key={item.id} value={item.id}>
                  {item.title}
                </option>
              ))}
            </select>
            <span>{new Date(job.start).toLocaleTimeString()}</span>
          </div>
          <table class="profile-table">
            <thead>
              <tr>
                {ProfileTable.columns.map((column) => (
                  <th key={column.id} aria-sort={table.getAriaSort(column.id)}>
                    <button class="profile-sort" onClick={() => setTable(table.selectColumn(column.id))}>
                      {column.label}
                      {table.column === column.id && (table.direction === 'ascending' ? ' ↑' : ' ↓')}
                    </button>
                  </th>
                ))}
              </tr>
            </thead>
            <tbody>
              {functions.map((item, index) => (
                <tr key={`${item.name}:${index}`}>
                  <td>
                    {item.location === undefined ? (
                      <span>{item.name}</span>
                    ) : (
                      <button
                        class="profile-function"
                        title={`${item.location.uri}:${item.location.line}:${item.location.character}`}
                        onClick={() => channel.post({ type: 'openSource', location: item.location! })}
                      >
                        {item.name}
                      </button>
                    )}
                    {item.location === undefined ? <span class="profile-native">native</span> : null}
                  </td>
                  <td>{item.calls.toLocaleString()}</td>
                  <td>{ProfileTable.formatTime(item.selfMicroseconds)}</td>
                  <td>{ProfileTable.formatTime(item.totalMicroseconds)}</td>
                  <td>{ProfileTable.formatTime(item.waitMicroseconds)}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
    </Pane>
  );
}

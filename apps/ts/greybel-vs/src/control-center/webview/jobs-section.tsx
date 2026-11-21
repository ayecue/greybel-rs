import type { JobOutcome, JobRecord } from '../../jobs/job';
import { IconButton, Pane } from '../../setup/webview/controls';
import type { ControlCenterChannel } from './channel';
import { ListRow } from './list-row';
import type { PaneToggle } from './pane-state';

const OUTCOMES: Record<JobOutcome, { readonly icon: string; readonly text: string; readonly className: string }> = {
  success: { icon: 'pass', text: 'Done', className: 'success' },
  failure: { icon: 'error', text: 'Failed', className: 'failure' },
  cancellation: { icon: 'circle-slash', text: 'Stopped', className: 'muted' },
  replacement: { icon: 'debug-restart', text: 'Replaced by a newer one', className: 'muted' }
};

/** `1.2 s`, `3 min 4 s`. */
function formatDuration(milliseconds: number): string {
  if (milliseconds < 60_000) return `${(milliseconds / 1000).toFixed(1)} s`;

  const seconds = Math.round(milliseconds / 1000);

  return `${Math.floor(seconds / 60)} min ${seconds % 60} s`;
}

function formatTime(timestamp: number): string {
  return new Date(timestamp).toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' });
}

function ActiveJob({ job, channel }: { job: JobRecord; channel: ControlCenterChannel }) {
  const { progress } = job;
  const fraction = progress?.total ? (progress.count ?? 0) / progress.total : undefined;

  return (
    <ListRow
      icon="loading"
      isSpinning
      label={job.title}
      title={progress === undefined ? job.title : `${job.title}\n${progress.text}`}
      actions={
        <IconButton icon="debug-stop" label="Cancel" onClick={() => channel.post({ type: 'cancelJob', id: job.id })} />
      }
      details={
        <>
          {progress === undefined ? null : <div class="row-detail">{progress.text}</div>}
          <div class="row-progress" role="progressbar" aria-label={progress?.text ?? job.title}>
            {fraction === undefined ? (
              <span class="indeterminate" />
            ) : (
              <span style={{ width: `${Math.round(fraction * 100)}%` }} />
            )}
          </div>
        </>
      }
    />
  );
}

function JobHistoryEntry({ job }: { job: JobRecord }) {
  const outcome = OUTCOMES[job.outcome ?? 'success'];
  const duration = job.end === undefined ? '' : ` · ${formatDuration(job.end - job.start)}`;
  const hasFailure = job.outcome === 'failure' && Boolean(job.message);

  return (
    <ListRow
      icon={outcome.icon}
      iconClass={outcome.className}
      label={job.title}
      description={`${formatTime(job.start)}${duration}`}
      title={`${job.title}\n${outcome.text}${job.message ? `: ${job.message}` : ''}`}
      details={hasFailure ? <div class="row-detail failure">{job.message}</div> : null}
    />
  );
}

/** Running builds, imports, runs and debug sessions, then the latest ended ones. */
export function JobsSection({
  jobs,
  channel,
  toggle
}: {
  jobs: readonly JobRecord[];
  channel: ControlCenterChannel;
  toggle: PaneToggle;
}) {
  const activeJobs = jobs.filter((job) => job.outcome === undefined);
  const pastJobs = jobs.filter((job) => job.outcome !== undefined);

  return (
    <Pane
      title="Jobs"
      {...toggle}
      actions={
        <IconButton
          icon="clear-all"
          label="Clear the ended jobs"
          isDisabled={pastJobs.length === 0}
          onClick={() => channel.post({ type: 'clearHistory' })}
        />
      }
    >
      {jobs.length === 0 ? (
        <p class="empty">Builds, imports, runs and debug sessions appear here.</p>
      ) : (
        <ul class="rows">
          {activeJobs.map((job) => (
            <ActiveJob key={job.id} job={job} channel={channel} />
          ))}
          {pastJobs.map((job) => (
            <JobHistoryEntry key={job.id} job={job} />
          ))}
        </ul>
      )}
    </Pane>
  );
}

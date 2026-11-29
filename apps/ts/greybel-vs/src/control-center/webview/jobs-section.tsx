import { Fragment } from 'preact';
import { useState } from 'preact/hooks';

import type { JobKind, JobOutcome, JobRecord } from '../../jobs/job';
import { IconButton, Pane } from '../../setup/webview/controls';
import type { ControlCenterChannel } from './channel';
import { ListRow } from './list-row';
import type { PaneToggle } from './pane-state';

const RERUN_LABELS: Record<JobKind, string> = {
  build: 'Build again',
  import: 'Run again',
  run: 'Run again',
  debug: 'Debug again'
};

const OUTCOMES: Record<JobOutcome, { readonly icon: string; readonly text: string; readonly className: string }> = {
  success: { icon: 'pass', text: 'Done', className: 'success' },
  failure: { icon: 'error', text: 'Failed', className: 'failure' },
  cancellation: { icon: 'circle-slash', text: 'Stopped', className: 'muted' },
  replacement: { icon: 'debug-restart', text: 'Replaced by a newer one', className: 'muted' }
};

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
      hasSpinAnimation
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

function JobHistoryEntry({
  job,
  channel,
  onShowProfile
}: {
  job: JobRecord;
  channel: ControlCenterChannel;
  onShowProfile: (id: number) => void;
}) {
  const [isExpanded, setExpansion] = useState(false);
  const outcome = OUTCOMES[job.outcome ?? 'success'];
  const duration = job.end === undefined ? '' : ` · ${formatDuration(job.end - job.start)}`;
  const hasFailure = job.outcome === 'failure' && Boolean(job.message);
  const hasDetails = hasFailure || job.details.length > 0;
  const rerunLabel = RERUN_LABELS[job.kind];
  const outputSource = job.outputSource;

  return (
    <ListRow
      icon={outcome.icon}
      iconClass={outcome.className}
      label={job.title}
      description={`${formatTime(job.start)}${duration}`}
      title={`${job.title}\n${outcome.text}${job.message ? `: ${job.message}` : ''}`}
      onClick={hasDetails ? () => setExpansion(!isExpanded) : undefined}
      isExpanded={hasDetails ? isExpanded : undefined}
      actions={
        <>
          {outputSource === undefined ? null : (
            <IconButton
              icon="open-preview"
              label="Open output"
              onClick={() => channel.post({ type: 'openOutput', sourceId: outputSource })}
            />
          )}
          {job.profile === undefined ? null : (
            <IconButton icon="graph" label="Show profile" onClick={() => onShowProfile(job.id)} />
          )}
          {job.rerun === undefined ? null : (
            <IconButton
              icon="debug-restart"
              label={rerunLabel}
              onClick={() => channel.post({ type: 'rerunJob', id: job.id })}
            />
          )}
        </>
      }
      details={
        <>
          {hasFailure ? <div class="row-detail failure">{job.message}</div> : null}
          {job.details.length === 0 ? null : (
            <dl class="status job-details">
              {job.details.map((detail) => (
                <Fragment key={detail.label}>
                  <dt>{detail.label}</dt>
                  <dd>{detail.value}</dd>
                </Fragment>
              ))}
            </dl>
          )}
        </>
      }
    />
  );
}

export function JobsSection({
  jobs,
  channel,
  toggle,
  onShowProfile
}: {
  jobs: readonly JobRecord[];
  channel: ControlCenterChannel;
  toggle: PaneToggle;
  onShowProfile: (id: number) => void;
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
          isInactive={pastJobs.length === 0}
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
            <JobHistoryEntry key={job.id} job={job} channel={channel} onShowProfile={onShowProfile} />
          ))}
        </ul>
      )}
    </Pane>
  );
}

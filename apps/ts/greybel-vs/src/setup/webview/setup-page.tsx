import { useEffect, useMemo, useState } from 'preact/hooks';

import type { PanelEvent, SetupState } from '../messages';
import { SetupPlan, type SetupForm } from '../plan';
import { ActionBar, ReviewDialog, type LogLine } from './action-bar';
import { BepInExCard, HookCard, SteamLibraryCard, getPortToCheck } from './choice-cards';
import { GameCard } from './game-card';
import type { PageChannel } from './page-channel';

interface PortUsage {
  readonly port: number;
  readonly isInUse: boolean;
}

/** The setup page: the layout of greyhack-setup's window, with the extension running greyhack-setup. */
export function SetupPage({ channel }: { channel: PageChannel }) {
  const [state, setState] = useState<SetupState | null>(null);
  const [form, setForm] = useState<SetupForm | null>(null);
  const [log, setLog] = useState<readonly LogLine[]>([]);
  const [isInProgress, setIsInProgress] = useState(false);
  const [isReviewOpen, setIsReviewOpen] = useState(false);
  const [portUsage, setPortUsage] = useState<PortUsage | null>(null);
  const report = state?.report ?? null;
  const plan = useMemo(
    () => (report === null || state === null ? null : new SetupPlan(report, state.settingPort)),
    [report, state?.settingPort]
  );
  const result = plan === null || form === null ? null : plan.createResult(form);
  const portToCheck = getPortToCheck(report, form);

  useEffect(
    () =>
      channel.listen((event: PanelEvent) => {
        switch (event.type) {
          case 'state': {
            const { report: next, settingPort, resetsForm } = event.state;

            setState(event.state);
            if (next === null) setForm(null);
            else if (resetsForm) setForm(new SetupPlan(next, settingPort).createForm());
            break;
          }

          case 'file':
            setForm((current) => {
              if (current === null) return current;

              return event.target === 'bepinexZip'
                ? { ...current, bepinex: { kind: 'zip', file: event.path } }
                : { ...current, hook: { kind: 'file', file: event.path } };
            });
            break;
          case 'portUsage':
            setPortUsage({ port: event.port, isInUse: event.isInUse });
            break;
          case 'progress':
            setLog((lines) => [...lines, { text: event.message, isFailure: false }]);
            break;
          case 'completion':
            setLog((lines) => [...lines, { text: `Setup complete. ${event.message}`, isFailure: false }]);
            setIsInProgress(false);
            break;
          case 'failure':
            setLog((lines) => [...lines, { text: `Failure: ${event.message}`, isFailure: true }]);
            setIsInProgress(false);
            break;
        }
      }),
    [channel]
  );

  useEffect(() => channel.post({ type: 'ready' }), [channel]);

  useEffect(() => {
    if (portToCheck === null) return;
    channel.post({ type: 'checkPort', port: portToCheck });
  }, [channel, portToCheck]);

  const apply = () => {
    if (form === null) return;

    setIsReviewOpen(false);
    setIsInProgress(true);
    setLog([]);
    channel.post({ type: 'apply', form });
  };

  return (
    <div class="page">
      <header class="page-header">
        <h1>Grey Hack Setup</h1>
        <p class="note">Installs the message hook, the BepInEx plugin that connects Greybel to Grey Hack.</p>
      </header>
      <main>
        {state === null ? <p class="note">Searching for Grey Hack…</p> : <GameCard state={state} channel={channel} />}
        {state === null || report === null || form === null ? null : (
          <>
            <BepInExCard
              report={report}
              form={form}
              isDisabled={isInProgress}
              onChange={setForm}
              platform={state.platform}
              channel={channel}
            />
            <HookCard
              report={report}
              form={form}
              isDisabled={isInProgress}
              onChange={setForm}
              isPortInUse={portToCheck !== null && portUsage?.port === portToCheck && portUsage.isInUse}
              channel={channel}
            />
            <SteamLibraryCard state={state} form={form} isDisabled={isInProgress} onChange={setForm} />
          </>
        )}
      </main>
      <ActionBar
        result={report === null ? { kind: 'problem', problem: "Choose the game's folder first." } : result}
        log={log}
        isInProgress={isInProgress}
        onReview={() => setIsReviewOpen(true)}
      />
      {isReviewOpen && plan !== null && result?.kind === 'changes' ? (
        <ReviewDialog plan={plan} result={result} onApply={apply} onCancel={() => setIsReviewOpen(false)} />
      ) : null}
    </div>
  );
}

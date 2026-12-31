import type { ReactNode } from 'react';
import { Switch } from '../components/ui/Switch';
import { Row, SizeAndPlace } from '../keyboard/SizeAndPlace';
import type { useKeyboardSettings } from '../keyboard/useKeyboardSettings';
import { VoiceSwitch } from '../keyboard/VoiceSwitch';
import { SwitchCard } from './SwitchCard';

function Card({ title, hint, children }: { title: string; hint?: string; children: ReactNode }) {
  return (
    <section className="flex flex-col gap-3 rounded-[16px] border border-[var(--glass-border)] p-3.5" style={{ background: 'var(--surface-sunken)' }}>
      <div>
        <h3 className="text-[13px] font-semibold text-text">{title}</h3>
        {hint && <p className="text-[11.5px] text-muted">{hint}</p>}
      </div>
      {children}
    </section>
  );
}

/** The keys and the mouse on the screen, in the Alt+W panel. Which keys and how they look is on the Keyboard page. */
export function KeyboardTab({ keyboard }: { keyboard: ReturnType<typeof useKeyboardSettings> }) {
  const { settings, update, preview, commit, error } = keyboard;
  if (!settings) return null;
  return (
    <>
      <SwitchCard
        on={settings.enabled}
        title={settings.enabled ? 'The keys are on the screen' : 'The keys are off'}
        hint={settings.mouse ? 'Keys and mouse, lighting up as you press them' : 'Keys, lighting up as you press them'}
        label="Show the keys on the screen"
        onChange={() => void update({ enabled: !settings.enabled })}
      />
      {error && (
        <p className="callout callout-bad mx-5 mt-3 text-[12px] text-text" role="alert">
          {error}
        </p>
      )}
      <div className="mt-3 flex min-h-0 flex-1 flex-col gap-3 overflow-y-auto px-5 pb-5 [&>*]:shrink-0">
        <Card title="Size and position" hint={settings.enabled ? 'Seen on the screen at once. X goes from left to right, Y from top to bottom.' : 'Switch the keys on to see the changes on the screen.'}>
          <SizeAndPlace settings={settings} update={update} preview={preview} commit={commit} />
        </Card>
        <Card title="Mouse">
          <Row label="Show the mouse">
            <Switch label="Show the mouse" checked={settings.mouse} onChange={() => void update({ mouse: !settings.mouse })} />
          </Row>
          <Row label="Move them separately" hint="The mouse gets its own place">
            <Switch label="Move them separately" checked={settings.separate} disabled={!settings.mouse} onChange={() => void update({ separate: !settings.separate })} />
          </Row>
        </Card>
        <Card title="Voice">
          <VoiceSwitch checked={settings.voiceDot} onChange={(voiceDot) => void update({ voiceDot })} />
        </Card>
        <p className="px-1 text-[11.5px] text-muted">Which keys are shown, and their colours, you choose in the app under Keyboard.</p>
      </div>
    </>
  );
}

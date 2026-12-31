import { MemoryStick, ShieldCheck } from 'lucide-react';
import { useEffect, useState } from 'react';
import { invoke } from '../../lib/bridge';
import { messageOf } from '../../lib/errors';
import { notify } from '../../stores/notificationStore';
import { Button } from '../ui/Button';
import { GlassCard } from '../ui/GlassCard';

/** The memory test of Windows, and whether memory integrity is on. Both only lead to Windows, so every edition has them. */
export function WindowsChecks() {
  const [integrity, setIntegrity] = useState<boolean | null>(null);
  useEffect(() => {
    invoke<boolean | null>('memory_integrity').then(setIntegrity).catch(() => {});
  }, []);
  const test = () => invoke('memory_test_open').catch((error) => notify('high', 'Could not open the memory test', messageOf(error)));
  const security = () => invoke('windows_security_open').catch((error) => notify('high', 'Could not open Windows Security', messageOf(error)));
  return (
    <div className="grid gap-4 md:grid-cols-2">
      <GlassCard title="Memory test" subtitle="Finds faulty memory (RAM), a common cause of crashes. Windows asks when to restart; the result shows after you sign in again.">
        <Button className="self-start" variant="secondary" icon={MemoryStick} onClick={() => void test()}>Open the memory test</Button>
      </GlassCard>
      <GlassCard
        title="Memory integrity"
        subtitle="Keeps harmful drivers out of the core of Windows. It can cost a few frames in games. The app only shows it; you change it in Windows Security."
        actions={integrity === null ? undefined : <span className="status-pill" style={{ color: integrity ? 'var(--good)' : 'var(--warn)' }}>{integrity ? 'On' : 'Off'}</span>}
      >
        <Button className="self-start" variant="secondary" icon={ShieldCheck} onClick={() => void security()}>Open Windows Security</Button>
      </GlassCard>
    </div>
  );
}

import { locale } from '../../lang/say';
import { useEffect, useState } from 'react';
import { invoke } from '../../lib/bridge';
import { messageOf } from '../../lib/errors';
import { notify } from '../../stores/notificationStore';
import { Button } from '../ui/Button';
import { Dialog } from '../ui/Dialog';

export interface NetworkExtras {
  proxy: boolean;
  firewall: boolean;
}

function Extra({ checked, title, hint, onChange }: { checked: boolean; title: string; hint: string; onChange: () => void }) {
  return (
    <label className="flex cursor-pointer items-start gap-2.5 rounded-[var(--r-sm)] p-2.5" style={{ background: 'var(--surface-sunken)' }}>
      <input type="checkbox" className="mt-0.5" checked={checked} onChange={onChange} />
      <span>
        <span className="block text-[12.5px] font-medium text-text">{title}</span>
        <span className="block text-[12px] text-muted">{hint}</span>
      </span>
    </label>
  );
}

/** Asks before the network is reset, with two steps that are off by default. */
export function NetworkFixDialog({ open, onClose, onRun }: { open: boolean; onClose: () => void; onRun: (extras: NetworkExtras) => void }) {
  const [extras, setExtras] = useState<NetworkExtras>({ proxy: false, firewall: false });
  const [backup, setBackup] = useState<number | null>(null);
  const [restoring, setRestoring] = useState(false);
  useEffect(() => {
    if (!open) return;
    setExtras({ proxy: false, firewall: false });
    invoke<number | null>('firewall_backup').then(setBackup).catch(() => setBackup(null));
  }, [open]);

  const restore = async () => {
    setRestoring(true);
    try {
      await invoke('firewall_restore');
      notify('low', 'Firewall rules restored', 'They are as they were before the reset.');
      onClose();
    } catch (error) {
      notify('high', 'Could not restore the firewall rules', messageOf(error));
    } finally {
      setRestoring(false);
    }
  };

  return (
    <Dialog
      open={open}
      onClose={onClose}
      title="Fix network failure?"
      description="You will be offline for a moment. Winsock and TCP/IP are reset to defaults (VPN and custom network settings may need to be set again), and a restart is recommended afterwards."
      footer={
        <>
          <Button variant="ghost" onClick={onClose}>Cancel</Button>
          <Button variant="primary" onClick={() => onRun(extras)}>Run fix</Button>
        </>
      }
    >
      <div className="flex flex-col gap-2">
        <Extra checked={extras.proxy} title="Also reset the proxy of Windows" hint="For when Windows Update or the Store can't connect. Leave it off if your company uses a proxy." onChange={() => setExtras({ ...extras, proxy: !extras.proxy })} />
        <Extra checked={extras.firewall} title="Also reset the firewall rules" hint="Removes every rule you or your programs have added. They are backed up first, and you can bring them back here." onChange={() => setExtras({ ...extras, firewall: !extras.firewall })} />
        {backup !== null && (
          <div className="flex flex-wrap items-center justify-between gap-2 px-1 pt-1">
            <p className="text-[12px] text-muted">Firewall rules saved on {new Date(backup).toLocaleString(locale(), { dateStyle: 'medium', timeStyle: 'short' })}.</p>
            <Button size="sm" variant="secondary" loading={restoring} onClick={() => void restore()}>Restore them</Button>
          </div>
        )}
      </div>
    </Dialog>
  );
}

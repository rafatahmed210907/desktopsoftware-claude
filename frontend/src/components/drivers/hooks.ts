import { useEffect, useState } from 'react';
import { invoke } from '../../lib/bridge';
import { onBackendEvent } from '../../lib/events';
import { JOB_DONE_EVENT, JOB_PROGRESS_EVENT } from '../../types/jobs';
import type { JobProgress } from '../../types/jobs';

/** Whether the app runs elevated (installs and fixes need it). */
export function useElevated(): boolean | null {
  const [elevated, setElevated] = useState<boolean | null>(null);
  useEffect(() => {
    invoke<boolean>('app_is_elevated')
      .then((value) => setElevated(value === true))
      .catch(() => setElevated(false));
  }, []);
  return elevated;
}

/** Latest progress of the running job of one of `kinds`, or null. */
export function useJobProgress(kinds: string[]): JobProgress | null {
  const [progress, setProgress] = useState<JobProgress | null>(null);
  const key = kinds.join('|');
  useEffect(() => {
    const wanted = new Set(key.split('|'));
    let cancelled = false;
    const unlisten: (() => void)[] = [];
    void onBackendEvent<JobProgress>(JOB_PROGRESS_EVENT, (event) => {
      if (wanted.has(event.kind)) setProgress(event);
    }).then((fn) => (cancelled ? fn() : unlisten.push(fn)));
    void onBackendEvent<{ kind: string }>(JOB_DONE_EVENT, (event) => {
      if (wanted.has(event.kind)) setProgress(null);
    }).then((fn) => (cancelled ? fn() : unlisten.push(fn)));
    return () => {
      cancelled = true;
      unlisten.forEach((fn) => fn());
    };
  }, [key]);
  return progress;
}

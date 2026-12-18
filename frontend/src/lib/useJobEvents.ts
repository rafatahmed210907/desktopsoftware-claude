import { useEffect } from 'react';
import { useNotifications } from '../stores/notificationStore';
import { JOB_DONE_EVENT, JOB_PROGRESS_EVENT } from '../types/jobs';
import type { JobDone, JobProgress } from '../types/jobs';
import { onBackendEvent } from './events';

/** Feeds backend job events into the notification store for the app's lifetime. */
export function useJobEvents() {
  useEffect(() => {
    const { jobProgress, jobDone } = useNotifications.getState();
    const stops: (() => void)[] = [];
    let cancelled = false;
    void Promise.all([
      onBackendEvent<JobProgress>(JOB_PROGRESS_EVENT, jobProgress),
      onBackendEvent<JobDone>(JOB_DONE_EVENT, jobDone),
    ]).then((unlisteners) => {
      if (cancelled) unlisteners.forEach((stop) => stop());
      else stops.push(...unlisteners);
    });
    return () => {
      cancelled = true;
      stops.forEach((stop) => stop());
    };
  }, []);
}

import { useEffect } from 'react';
import { useNotifications } from '../stores/notificationStore';
import { JOB_DONE_EVENT, JOB_PROGRESS_EVENT } from '../types/jobs';
import type { JobDone, JobProgress } from '../types/jobs';
import { language, told } from '../lang/say';
import { invoke } from './bridge';
import { onBackendEvent } from './events';

/** Feeds backend job events into the notification store for the app's lifetime. */
export function useJobEvents() {
  useEffect(() => {
    const { jobProgress, jobDone } = useNotifications.getState();
    const stops: (() => void)[] = [];
    let cancelled = false;
    void Promise.all([
      onBackendEvent<JobProgress>(JOB_PROGRESS_EVENT, (job) => jobProgress({ ...job, title: told(job.title), message: told(job.message) })),
      onBackendEvent<JobDone>(JOB_DONE_EVENT, (job) => {
        const [title, summary] = [told(job.title), told(job.summary)];
        jobDone({ ...job, title, summary });
        // In English the backend says it itself.
        if (language() !== 'en') void invoke('job_notify', { title, body: summary }).catch(() => {});
      }),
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

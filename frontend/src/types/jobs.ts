// Mirrors crates/app/src/jobs.rs.

export type JobUndo =
  | { kind: 'quarantineRestore'; ids: string[] }
  | { kind: 'debloatRevert'; itemIds: string[] };

export interface JobProgress {
  id: string;
  kind: string;
  title: string;
  /** 0-100, or null while the amount of work is unknown. */
  percent: number | null;
  message: string;
}

export interface JobDone {
  id: string;
  kind: string;
  title: string;
  ok: boolean;
  summary: string;
  undo: JobUndo | null;
  finishedAtMs: number;
}

export const JOB_PROGRESS_EVENT = 'job://progress';
export const JOB_DONE_EVENT = 'job://done';

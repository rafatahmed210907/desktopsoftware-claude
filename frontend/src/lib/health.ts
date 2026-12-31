import { decimal } from '../lang/say';
import type { Tone } from '../components/ui/tone';
import type { DiskInfo } from '../types/metrics';
import type { ViewId } from '../types/models';

export interface HealthInput {
  cpuPercent?: number | undefined;
  ramPercent?: number | undefined;
  disks?: DiskInfo[] | null | undefined;
  junkBytes?: number | null | undefined;
  startupEnabled?: number | null | undefined;
  updateAvailable?: boolean | undefined;
}

export interface HealthIssue {
  id: string;
  label: string;
  detail: string;
  tone: Tone;
  /** Where to go to fix it. */
  view: ViewId;
  penalty: number;
}

export type HealthGrade = 'excellent' | 'good' | 'fair' | 'poor';

export interface HealthReport {
  score: number;
  grade: HealthGrade;
  /** Biggest problems first. */
  issues: HealthIssue[];
}

const GB = 1024 ** 3;
const MB = 1024 ** 2;

export const GRADE_LABEL: Record<HealthGrade, string> = {
  excellent: 'Excellent',
  good: 'Good',
  fair: 'Needs attention',
  poor: 'Poor',
};

export const GRADE_TONE: Record<HealthGrade, Tone> = {
  excellent: 'good',
  good: 'accent',
  fair: 'warn',
  poor: 'bad',
};

function gradeFor(score: number): HealthGrade {
  if (score >= 90) return 'excellent';
  if (score >= 75) return 'good';
  if (score >= 55) return 'fair';
  return 'poor';
}

function formatGb(bytes: number): string {
  return bytes >= GB ? `${decimal(bytes / GB, 1)} GB` : `${Math.round(bytes / MB)} MB`;
}

/**
 * PC health score (0-100) from the signals the dashboard already has.
 * Each problem subtracts a fixed penalty and becomes an actionable issue;
 * missing inputs are simply not scored, never guessed.
 */
export function computeHealth(input: HealthInput): HealthReport {
  const issues: HealthIssue[] = [];

  for (const disk of input.disks ?? []) {
    if (disk.totalBytes > 0) {
      const freeRatio = disk.freeBytes / disk.totalBytes;
      if (freeRatio < 0.1) {
        issues.push({ id: `space-${disk.id}`, label: `${disk.mount} is almost full`, detail: `${formatGb(disk.freeBytes)} free`, tone: 'bad', view: 'disks', penalty: 25 });
      } else if (freeRatio < 0.2) {
        issues.push({ id: `space-${disk.id}`, label: `${disk.mount} is getting full`, detail: `${formatGb(disk.freeBytes)} free`, tone: 'warn', view: 'disks', penalty: 12 });
      }
    }
    if (disk.health.status === 'critical') {
      issues.push({ id: `smart-${disk.id}`, label: `${disk.mount} reports a failure risk`, detail: disk.health.reason, tone: 'bad', view: 'disks', penalty: 30 });
    } else if (disk.health.status === 'warning') {
      issues.push({ id: `smart-${disk.id}`, label: `${disk.mount} health warning`, detail: disk.health.reason, tone: 'warn', view: 'disks', penalty: 10 });
    }
  }

  const junk = input.junkBytes ?? 0;
  if (junk > 5 * GB) {
    issues.push({ id: 'junk', label: 'Lots of junk files', detail: `${formatGb(junk)} can be cleaned`, tone: 'warn', view: 'cleaner', penalty: 15 });
  } else if (junk > 1 * GB) {
    issues.push({ id: 'junk', label: 'Junk files piling up', detail: `${formatGb(junk)} can be cleaned`, tone: 'warn', view: 'cleaner', penalty: 8 });
  } else if (junk > 200 * MB) {
    issues.push({ id: 'junk', label: 'Some junk files', detail: `${formatGb(junk)} can be cleaned`, tone: 'accent', view: 'cleaner', penalty: 3 });
  }

  const startup = input.startupEnabled ?? 0;
  if (startup > 15) {
    issues.push({ id: 'startup', label: 'Heavy startup', detail: `${startup} apps launch with Windows`, tone: 'warn', view: 'startup', penalty: 10 });
  } else if (startup > 8) {
    issues.push({ id: 'startup', label: 'Busy startup', detail: `${startup} apps launch with Windows`, tone: 'accent', view: 'startup', penalty: 5 });
  }

  const ram = input.ramPercent;
  if (ram !== undefined && ram > 90) {
    issues.push({ id: 'ram', label: 'Memory is nearly full', detail: `${Math.round(ram)}% in use`, tone: 'warn', view: 'performance', penalty: 10 });
  } else if (ram !== undefined && ram > 80) {
    issues.push({ id: 'ram', label: 'Memory pressure', detail: `${Math.round(ram)}% in use`, tone: 'accent', view: 'performance', penalty: 5 });
  }

  const cpu = input.cpuPercent;
  if (cpu !== undefined && cpu > 90) {
    issues.push({ id: 'cpu', label: 'CPU is maxed out', detail: `${Math.round(cpu)}% busy`, tone: 'warn', view: 'performance', penalty: 5 });
  }

  if (input.updateAvailable) {
    issues.push({ id: 'update', label: 'Update available', detail: 'A newer version of the utility is ready', tone: 'accent', view: 'updater', penalty: 5 });
  }

  issues.sort((a, b) => b.penalty - a.penalty);
  const score = Math.max(0, Math.min(100, 100 - issues.reduce((sum, issue) => sum + issue.penalty, 0)));
  return { score, grade: gradeFor(score), issues };
}

import { describe, expect, it } from 'vitest';
import type { DiskInfo } from '../types/metrics';
import { computeHealth } from './health';

const GB = 1024 ** 3;

function disk(overrides: Partial<DiskInfo> = {}): DiskInfo {
  return {
    id: 'c', name: 'OS', mount: 'C:\\', kind: 'ssd', fileSystem: 'NTFS',
    totalBytes: 500 * GB, freeBytes: 250 * GB, usedBytes: 250 * GB,
    health: { status: 'good' },
    ...overrides,
  };
}

describe('computeHealth', () => {
  it('scores a clean machine as excellent', () => {
    const report = computeHealth({ cpuPercent: 10, ramPercent: 40, disks: [disk()], junkBytes: 50 * 1024 ** 2, startupEnabled: 4 });
    expect(report.score).toBe(100);
    expect(report.grade).toBe('excellent');
    expect(report.issues).toEqual([]);
  });

  it('penalizes a nearly full or failing disk and ranks worst first', () => {
    const report = computeHealth({
      disks: [disk({ freeBytes: 20 * GB }), disk({ id: 'd', mount: 'D:\\', health: { status: 'critical', reason: 'SMART predicts failure' } })],
    });
    expect(report.issues.map((issue) => issue.id)).toEqual(['smart-d', 'space-c']);
    expect(report.score).toBe(45);
    expect(report.grade).toBe('poor');
  });

  it('turns junk, startup, memory and updates into actionable issues', () => {
    const report = computeHealth({ junkBytes: 2 * GB, startupEnabled: 10, ramPercent: 85, updateAvailable: true });
    expect(report.issues.map((issue) => issue.view).sort()).toEqual(['cleaner', 'performance', 'startup', 'updater']);
    expect(report.score).toBe(100 - 8 - 5 - 5 - 5);
    expect(report.grade).toBe('good');
  });

  it('does not score inputs it does not have', () => {
    expect(computeHealth({}).score).toBe(100);
  });

  it('never goes below zero', () => {
    const failing = disk({ freeBytes: 1 * GB, health: { status: 'critical', reason: 'x' } });
    expect(computeHealth({ disks: [failing, { ...failing, id: 'd' }, { ...failing, id: 'e' }] }).score).toBe(0);
  });
});

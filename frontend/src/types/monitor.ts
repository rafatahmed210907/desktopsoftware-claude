// Mirrors crates/core-process.

export interface ProcessInfo {
  pid: number;
  parentPid: number | null;
  name: string;
  exe: string | null;
  cpuPercent: number;
  memoryBytes: number;
  diskReadPerSec: number;
  diskWritePerSec: number;
  startTime: number;
  critical: boolean;
}

export type Priority = 'idle' | 'belowNormal' | 'normal' | 'aboveNormal' | 'high';

export type ServiceState = 'running' | 'stopped' | 'startPending' | 'stopPending' | 'paused' | 'other';
export type StartType = 'automatic' | 'delayed' | 'manual' | 'disabled' | 'boot' | 'system';

export interface ServiceInfo {
  name: string;
  displayName: string;
  description: string;
  state: ServiceState;
  startType: StartType;
  pid: number | null;
  canStop: boolean;
  protected: boolean;
}

export interface ServicesView {
  services: ServiceInfo[];
  changed: Record<string, StartType>;
}

export const START_TYPE_LABEL: Record<StartType, string> = {
  automatic: 'Automatic',
  delayed: 'Automatic (delayed)',
  manual: 'Manual',
  disabled: 'Disabled',
  boot: 'Boot',
  system: 'System',
};

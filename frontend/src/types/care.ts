export type Outcome = 'fine' | 'repaired' | 'failed';

export interface RepairStep {
  label: string;
  outcome: Outcome;
  detail: string;
}

export interface Hibernation {
  supported: boolean;
  on: boolean;
  /** How much `hiberfil.sys` takes. */
  fileBytes: number;
  fastStartup: boolean;
  /** Hibernate stands in the power menu. */
  inMenu: boolean;
}

export interface WakeTask {
  path: string;
  name: string;
  wakes: boolean;
  enabled: boolean;
}

export interface BatteryHealth {
  name: string;
  /** In milliwatt hours. */
  design: number;
  full: number;
  cycles: number | null;
}

import type { Plugin } from 'vite';
declare global {
  interface ImportMeta {
    readonly dirname: string;
  }
}
export function texts(root: string): Plugin;
export function transform(path: string, code: string, known: string[]): string | null;

// Typed wrappers around the Rust commands (src-tauri/src/lib.rs).
import { invoke } from '@tauri-apps/api/core';
import type { ModuleManifest } from './sdk/types';

export interface RegistryEntry extends ModuleManifest {
  file: string;
  integrity: string;
}
export interface Registry {
  sdk: string;
  modules: RegistryEntry[];
}
export interface FoundSave {
  path: string;
  name: string;
  size: number;
  modified: number;
}
export interface Backup {
  path: string;
  original: string;
  size: number;
  created: number;
}

export const catalog = () => invoke<{ registry: Registry; offline: boolean }>('catalog');
export const moduleCode = (m: RegistryEntry) => invoke<string>('module_code', { file: m.file, integrity: m.integrity });
export const scan = (games: { id: string; locations: string[]; patterns: string[] }[]) => invoke<Record<string, FoundSave[]>>('scan', { games });
export const pickSave = (title: string) => invoke<string | null>('pick_save', { title });
export const readSave = async (path: string) => new Uint8Array(await invoke<ArrayBuffer>('read_save', { path }));

const raw = (path: string, game: string) => ({ headers: { 'x-path': encodeURIComponent(path), 'x-game': encodeURIComponent(game) } });
export const writeSave = (path: string, game: string, data: Uint8Array) => invoke<Backup>('write_save', data, raw(path, game));
export const saveAs = (name: string, data: Uint8Array) => invoke<string | null>('save_as', data, raw(name, ''));
export const listBackups = (path: string, game: string) => invoke<Backup[]>('list_backups', { path, game });
export const restoreBackup = (backup: string, game: string) => invoke<string>('restore_backup', { backup, game });
export const reveal = (args: { path?: string; game?: string }) => invoke<void>('reveal', args);

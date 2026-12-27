import type { EditorSchema, SaveFile, Text, ValidationIssue } from './sdk/types';

export type Request =
  | { id: number; type: 'open'; code: string; files: SaveFile[] }
  | { id: number; type: 'save'; data: unknown };

export type Response =
  | { id: number; ok: true; type: 'opened'; data: unknown; schema: EditorSchema; detected: boolean }
  | { id: number; ok: true; type: 'saved'; files: SaveFile[]; issues: ValidationIssue[] }
  | { id: number; ok: false; error: Text };

type DistributiveOmit<T, K extends PropertyKey> = T extends unknown ? Omit<T, K> : never;
export type RequestBody = DistributiveOmit<Request, 'id'>;

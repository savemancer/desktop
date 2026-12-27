/// <reference lib="webworker" />
// Module code runs here, never in the window. The worker is a blob (see vite.config.ts), so it inherits
// the window's CSP: no network. The code was checked against the catalog's sha384 in Rust.
import type { GameModule, SaveFile, Text } from './sdk/types';
import type { Request, Response } from './protocol';

let current: { module: GameModule; original: SaveFile[] } | undefined;

async function handle(req: Request): Promise<Response> {
  if (req.type === 'open') {
    const url = URL.createObjectURL(new Blob([req.code], { type: 'text/javascript' }));
    try {
      const module = (await import(/* @vite-ignore */ url)).default as GameModule;
      const detected = module.detect ? module.detect(req.files) : true;
      const data = module.parse(req.files);
      current = { module, original: req.files };
      return { id: req.id, ok: true, type: 'opened', data, schema: module.schema(data), detected };
    } finally {
      URL.revokeObjectURL(url);
    }
  }
  if (!current) throw new Error('open a save first');
  const issues = current.module.validate?.(req.data) ?? [];
  const files = issues.some((i) => i.severity === 'error') ? [] : current.module.serialize(req.data, current.original);
  return { id: req.id, ok: true, type: 'saved', files, issues };
}

self.onmessage = async (event: MessageEvent<Request>) => {
  let res: Response;
  try {
    res = await handle(event.data);
  } catch (err) {
    const text = err instanceof Error && 'text' in err ? (err as { text: Text }).text : undefined;
    res = { id: event.data.id, ok: false, error: text ?? (err instanceof Error ? err.message : String(err)) };
  }
  self.postMessage(res, res.ok && res.type === 'saved' ? res.files.map((f) => f.data.buffer as ArrayBuffer) : []);
};

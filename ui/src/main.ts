import './style.css';
import * as api from './api';
import type { FoundSave, RegistryEntry } from './api';
import { formatDate, formatSize, locale, setLocale, tx, ui } from './i18n';
import type { RequestBody, Response } from './protocol';
import { Editor, el } from './render';
import type { EditorSchema, SaveFile } from './sdk/types';
import ModuleWorker from './worker?worker&inline';

const app = document.getElementById('app')!;
const $ = <T extends HTMLElement>(id: string) => document.getElementById(id) as T;

let modules: RegistryEntry[] = [];
let found: Record<string, FoundSave[]> = {};
let scanning = false;
let view: { kind: 'home' } | { kind: 'editor'; session: Session } = { kind: 'home' };

// ---------- module sandbox ----------
class Sandbox {
  private worker = new ModuleWorker();
  private seq = 0;
  private pending = new Map<number, (r: Response) => void>();
  constructor() {
    this.worker.onmessage = (e: MessageEvent<Response>) => {
      this.pending.get(e.data.id)?.(e.data);
      this.pending.delete(e.data.id);
    };
  }
  call(body: RequestBody): Promise<Response> {
    const id = ++this.seq;
    return new Promise((resolve) => {
      this.pending.set(id, resolve);
      this.worker.postMessage({ ...body, id });
    });
  }
  close(): void {
    this.worker.terminate();
  }
}

interface Session {
  entry: RegistryEntry;
  path: string;
  name: string;
  sandbox: Sandbox;
  editor?: Editor;
  message?: { text: string; kind: 'ok' | 'error' | 'info' };
}

// ---------- catalog and scan ----------
async function loadCatalog(): Promise<void> {
  app.replaceChildren(el('p', 'muted center', ui('loadingCatalog')));
  try {
    const { registry, offline } = await api.catalog();
    modules = registry.modules.slice().sort((a, b) => tx(a.game).localeCompare(tx(b.game)));
    const badge = $('offline');
    badge.hidden = !offline;
    badge.textContent = ui('offline');
    await rescan();
  } catch (err) {
    app.replaceChildren(el('div', 'card error-card', `${ui('catalogError')}: ${String(err)}`));
  }
}

async function rescan(): Promise<void> {
  scanning = true;
  if (view.kind === 'home') renderHome();
  try {
    const games = modules.map((m) => ({
      id: m.id,
      locations: Object.values(m.saveLocations ?? {}).flat().map((l) => (typeof l === 'string' ? l : l.en)),
      patterns: m.files.map((f) => f.pattern),
    }));
    found = await api.scan(games);
  } finally {
    scanning = false;
    if (view.kind === 'home') renderHome();
  }
}

// ---------- home ----------
function renderHome(): void {
  view = { kind: 'home' };
  const withSaves = modules.filter((m) => (found[m.id]?.length ?? 0) > 0);
  const foundCard = el('section', 'card');
  foundCard.append(el('h2', 'card-title', ui('found')));
  if (scanning) foundCard.append(el('p', 'muted', ui('scanning')));
  else if (withSaves.length === 0) foundCard.append(el('p', 'muted', ui('foundNone')));
  for (const m of withSaves) foundCard.append(gameSaves(m, found[m.id]!));

  const all = el('section', 'card');
  all.append(el('h2', 'card-title', ui('allGames')));
  const list = el('div', 'game-list');
  for (const m of modules) {
    const row = el('div', 'game-row');
    const info = el('div', 'game-info');
    info.append(el('strong', '', m.game), el('span', `badge status-${m.status}`, ui('status')[m.status]));
    if (m.description) info.append(el('small', 'muted', m.description));
    const open = el('button', 'ghost', ui('openFile'));
    open.type = 'button';
    open.onclick = async () => {
      const path = await api.pickSave(ui('pickTitle'));
      if (path) void openSave(m, path);
    };
    row.append(info, open);
    list.append(row);
  }
  all.append(list);
  app.replaceChildren(foundCard, all);
}

function gameSaves(m: RegistryEntry, saves: FoundSave[]): HTMLElement {
  const block = el('div', 'game-saves');
  block.append(el('h3', '', m.game));
  const list = el('div', 'save-list');
  const LIMIT = 5;
  const row = (s: FoundSave) => {
    const b = el('button', 'save-row');
    b.type = 'button';
    b.title = s.path;
    const left = el('span', 'save-name', s.name);
    const right = el('span', 'muted', `${formatDate(s.modified)} · ${formatSize(s.size)}`);
    b.append(left, right);
    b.onclick = () => void openSave(m, s.path);
    return b;
  };
  saves.slice(0, LIMIT).forEach((s) => list.append(row(s)));
  if (saves.length > LIMIT) {
    const more = el('button', 'link', ui('more')(saves.length - LIMIT));
    more.type = 'button';
    more.onclick = () => {
      more.remove();
      saves.slice(LIMIT).forEach((s) => list.append(row(s)));
    };
    list.append(more);
  }
  block.append(list);
  return block;
}

// ---------- editor ----------
async function openSave(entry: RegistryEntry, path: string, message?: Session['message']): Promise<void> {
  if (view.kind === 'editor') view.session.sandbox.close();
  const name = path.split(/[\\/]/).pop() ?? 'save';
  const session: Session = { entry, path, name, sandbox: new Sandbox(), message };
  view = { kind: 'editor', session };
  app.replaceChildren(el('p', 'muted center', ui('opening')));
  try {
    const [code, data] = await Promise.all([api.moduleCode(entry), api.readSave(path)]);
    const files: SaveFile[] = [{ name, data }];
    const res = await session.sandbox.call({ type: 'open', code, files });
    if (view.kind !== 'editor' || view.session !== session) return;
    if (!res.ok) throw new Error(tx(res.error));
    if (res.type !== 'opened') return;
    if (!res.detected) throw new Error(ui('notThisGame'));
    renderEditor(session, res.data, res.schema);
  } catch (err) {
    renderEditorError(session, err instanceof Error ? err.message : String(err));
  }
}

function editorHeader(session: Session): HTMLElement {
  const head = el('div', 'editor-head');
  const back = el('button', 'ghost', ui('back'));
  back.type = 'button';
  back.onclick = () => {
    if (session.editor?.changedCount && !confirm(ui('unsavedLeave'))) return;
    session.sandbox.close();
    renderHome();
  };
  const title = el('div', 'editor-title');
  title.append(el('h1', '', session.entry.game));
  const pathRow = el('div', 'path-row');
  const reveal = el('button', 'link', ui('showFile'));
  reveal.type = 'button';
  reveal.onclick = () => void api.reveal({ path: session.path });
  pathRow.append(el('code', '', session.path), reveal);
  title.append(pathRow);
  head.append(back, title);
  return head;
}

function renderEditorError(session: Session, text: string): void {
  app.replaceChildren(editorHeader(session), el('div', 'card error-card', text));
}

function renderEditor(session: Session, data: unknown, schema: EditorSchema): void {
  const status = el('p', 'status');
  const setMessage = (m?: Session['message']) => {
    status.hidden = !m;
    if (m) {
      status.textContent = m.text;
      status.className = `status ${m.kind}`;
    }
  };
  setMessage(session.message);

  const note = el('p', 'note', ui('closeGame'));
  const experimental = session.entry.status === 'experimental' ? el('p', 'note warn', ui('experimental')) : null;
  const root = el('section', 'editor');
  const bar = el('div', 'savebar');
  const count = el('span', 'count', ui('noChanges'));
  const reset = el('button', 'ghost', ui('reset'));
  const saveAs = el('button', 'ghost', ui('saveAs'));
  const write = el('button', '', ui('writeBack'));
  for (const b of [reset, saveAs, write]) b.type = 'button';
  bar.append(count, reset, saveAs, write);

  const onChange = (n: number) => {
    count.textContent = n ? ui('changes')(n) : ui('noChanges');
    write.disabled = n === 0;
    reset.disabled = n === 0;
  };
  const editor = new Editor(root, schema, data, onChange);
  session.editor = editor;
  onChange(0);

  const serialize = async (): Promise<Uint8Array | undefined> => {
    const res = await session.sandbox.call({ type: 'save', data });
    if (!res.ok) {
      setMessage({ text: tx(res.error), kind: 'error' });
      return undefined;
    }
    if (res.type !== 'saved') return undefined;
    editor.showIssues(res.issues);
    const file = res.files[0];
    if (!file) {
      setMessage({ text: ui('errors'), kind: 'error' });
      return undefined;
    }
    return file.data;
  };

  write.onclick = async () => {
    write.disabled = true;
    try {
      const bytes = await serialize();
      if (!bytes) return;
      await api.writeSave(session.path, session.entry.id, bytes);
      // Reopen: the written file is the new original
      await openSave(session.entry, session.path, { text: ui('written'), kind: 'ok' });
    } catch (err) {
      setMessage({ text: String(err), kind: 'error' });
    } finally {
      write.disabled = editor.changedCount === 0;
    }
  };
  saveAs.onclick = async () => {
    try {
      const bytes = await serialize();
      if (!bytes) return;
      const where = await api.saveAs(session.name, bytes);
      if (where) setMessage({ text: ui('savedAs')(where), kind: 'ok' });
    } catch (err) {
      setMessage({ text: String(err), kind: 'error' });
    }
  };
  reset.onclick = () => void openSave(session.entry, session.path);

  app.replaceChildren(editorHeader(session), status, ...(experimental ? [experimental] : []), note, root, backupsCard(session), bar);
}

function backupsCard(session: Session): HTMLElement {
  const card = el('details', 'card backups');
  const summary = el('summary', 'card-title', ui('backups'));
  const body = el('div');
  card.append(summary, body);
  card.ontoggle = async () => {
    if (!card.open) return;
    const list = await api.listBackups(session.path, session.entry.id).catch(() => []);
    body.replaceChildren();
    if (list.length === 0) body.append(el('p', 'muted', ui('noBackups')));
    for (const b of list) {
      const row = el('div', 'backup-row');
      row.append(el('span', '', formatDate(b.created)), el('span', 'muted', formatSize(b.size)));
      const restore = el('button', 'small ghost', ui('restore'));
      restore.type = 'button';
      restore.onclick = async () => {
        if (!confirm(ui('confirmRestore'))) return;
        try {
          await api.restoreBackup(b.path, session.entry.id);
          await openSave(session.entry, session.path, { text: ui('restored'), kind: 'ok' });
        } catch (err) {
          alert(String(err));
        }
      };
      row.append(restore);
      body.append(row);
    }
    const folder = el('button', 'link', ui('showFolder'));
    folder.type = 'button';
    folder.onclick = () => void api.reveal({ game: session.entry.id });
    body.append(folder);
  };
  return card;
}

// ---------- header ----------
function renderChrome(): void {
  document.documentElement.lang = locale;
  $('rescan').textContent = ui('rescan');
  $('lang').textContent = locale === 'ru' ? 'EN' : 'RU';
  $('offline').textContent = ui('offline');
}

$('home').onclick = () => {
  if (view.kind === 'editor') {
    if (view.session.editor?.changedCount && !confirm(ui('unsavedLeave'))) return;
    view.session.sandbox.close();
  }
  renderHome();
};
$('rescan').onclick = () => void rescan();
$('lang').onclick = () => {
  setLocale(locale === 'ru' ? 'en' : 'ru');
  renderChrome();
  if (view.kind === 'home') renderHome();
  else view.session.editor?.rerender();
};

renderChrome();
void loadCatalog();

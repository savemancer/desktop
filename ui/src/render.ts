// Renders a module's declarative schema (same field kinds as on savemancer.com) and tracks changes.
import { tx, ui } from './i18n';
import { getPath, joinPath, setPath } from './sdk/path';
import type { EditorSchema, Field, Text, ValidationIssue } from './sdk/types';

export class Editor {
  private original = new Map<string, unknown>();
  private changed = new Set<string>();

  constructor(
    private root: HTMLElement,
    private schema: EditorSchema,
    private data: unknown,
    private onChange: (changed: number) => void,
  ) {
    this.render();
  }

  get changedCount(): number {
    return this.changed.size;
  }

  showIssues(issues: ValidationIssue[]): void {
    this.root.querySelectorAll('.field').forEach((f) => f.classList.remove('has-issue', 'error', 'warning'));
    this.root.querySelectorAll('.issue-text').forEach((n) => n.remove());
    for (const issue of issues) {
      const input = this.root.querySelector<HTMLElement>(`[data-path="${CSS.escape(issue.path)}"]`);
      const row = input?.closest('.field');
      if (!row) continue;
      row.classList.add('has-issue', issue.severity);
      row.append(el('small', 'issue-text', issue.message));
    }
  }

  rerender(): void {
    this.render();
  }

  private render(): void {
    this.root.replaceChildren();
    const tabs = el('nav', 'tabs');
    const body = el('div', 'tab-body');
    this.root.append(tabs, body);
    this.schema.tabs.forEach((tab, i) => {
      const button = el('button', 'tab', tab.label);
      button.type = 'button';
      button.onclick = () => {
        tabs.querySelectorAll('.tab').forEach((b) => b.setAttribute('aria-selected', 'false'));
        button.setAttribute('aria-selected', 'true');
        body.replaceChildren(...tab.fields.map((f) => this.field(f, '')));
      };
      tabs.append(button);
      if (i === 0) button.click();
    });
    if (this.schema.tabs.length < 2) tabs.hidden = true;
  }

  private track(path: string, input: HTMLElement, value: unknown): void {
    if (!this.original.has(path)) this.original.set(path, value);
    const isChanged = this.original.get(path) !== value;
    if (isChanged) this.changed.add(path);
    else this.changed.delete(path);
    input.closest('.field')?.classList.toggle('changed', isChanged);
    this.onChange(this.changed.size);
  }

  private field(field: Field, base: string): HTMLElement {
    if (field.kind === 'group') {
      const details = el('details', 'group');
      details.open = !field.collapsed;
      details.append(el('summary', '', field.label), ...field.fields.map((f) => this.field(f, base)));
      return details;
    }
    const path = joinPath(base, field.path);
    if (field.kind === 'list') {
      const items = (getPath(this.data, path) as unknown[]) ?? [];
      const wrap = el('div', 'list');
      wrap.append(el('h3', '', field.label));
      items.forEach((item, i) => {
        const details = el('details', 'group');
        details.open = false;
        const summary = el('summary', '', format(field.itemLabel, item));
        details.append(summary, ...field.fields.map((f) => this.field(f, joinPath(path, i))));
        details.addEventListener('input', () => (summary.textContent = format(field.itemLabel, item)));
        wrap.append(details);
      });
      return wrap;
    }

    const row = el('div', 'field');
    const label = el('label', 'field-label', field.label);
    const control = el('div', 'field-control');
    const value = getPath(this.data, path);
    if (!this.original.has(path)) this.original.set(path, value);
    let input: HTMLInputElement | HTMLSelectElement;

    switch (field.kind) {
      case 'number': {
        const n = (input = document.createElement('input'));
        n.type = 'number';
        n.value = String(value);
        if (field.min !== undefined) n.min = String(field.min);
        if (field.max !== undefined) n.max = String(field.max);
        n.step = field.integer === false ? 'any' : '1';
        n.oninput = () => {
          const ok = n.value !== '' && n.checkValidity();
          n.classList.toggle('invalid', !ok);
          if (!ok) return;
          setPath(this.data, path, Number(n.value));
          this.track(path, n, Number(n.value));
        };
        control.append(n);
        if (field.max !== undefined && !field.readonly) {
          const max = el('button', 'small ghost', ui('max'));
          max.type = 'button';
          max.onclick = () => {
            n.value = String(field.max);
            n.dispatchEvent(new Event('input'));
          };
          control.append(max);
        }
        break;
      }
      case 'text': {
        const t = (input = document.createElement('input'));
        t.value = String(value ?? '');
        if (field.maxLength !== undefined) t.maxLength = field.maxLength;
        t.oninput = () => {
          setPath(this.data, path, t.value);
          this.track(path, t, t.value);
        };
        control.append(t);
        break;
      }
      case 'toggle': {
        const c = (input = document.createElement('input'));
        c.type = 'checkbox';
        c.checked = Boolean(value);
        c.onchange = () => {
          setPath(this.data, path, c.checked);
          this.track(path, c, c.checked);
        };
        control.append(c);
        break;
      }
      case 'select': {
        const s = (input = document.createElement('select'));
        for (const opt of field.options) s.append(new Option(tx(opt.label), String(opt.value), false, opt.value === value));
        if (!field.options.some((o) => o.value === value)) s.append(new Option(`? (${String(value)})`, String(value), false, true));
        s.onchange = () => {
          const v = typeof value === 'number' ? Number(s.value) : s.value;
          setPath(this.data, path, v);
          this.track(path, s, v);
        };
        control.append(s);
        break;
      }
    }
    input.id = `f-${path}`;
    label.htmlFor = input.id;
    input.disabled = Boolean(field.readonly);
    input.dataset.path = path;
    row.append(label, control);
    if (field.hint) row.append(el('small', 'hint', field.hint));
    return row;
  }
}

function format(template: Text, item: unknown): string {
  return tx(template).replace(/\{([\w.]+)\}/g, (_, key: string) => String(getPath(item, key) ?? ''));
}

export function el<K extends keyof HTMLElementTagNameMap>(tag: K, className = '', text?: Text): HTMLElementTagNameMap[K] {
  const node = document.createElement(tag);
  if (className) node.className = className;
  if (text !== undefined) node.textContent = tx(text);
  return node;
}

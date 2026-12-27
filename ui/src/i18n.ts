import type { Locale, Text } from './sdk/types';
import { resolveText } from './sdk/types';

const saved = localStorage.getItem('locale');
export let locale: Locale = saved === 'ru' || saved === 'en' ? saved : navigator.language.toLowerCase().startsWith('ru') ? 'ru' : 'en';

export function setLocale(next: Locale): void {
  locale = next;
  localStorage.setItem('locale', next);
  document.documentElement.lang = next;
}

export const tx = (text: Text | undefined): string => resolveText(text, locale);

const dict = {
  found: { en: 'Saves on this computer', ru: 'Сейвы на этом компьютере' },
  foundNone: {
    en: 'No saves found for the supported games. Open a file manually from the list below.',
    ru: 'Сейвов поддерживаемых игр не нашлось. Откройте файл вручную из списка ниже.',
  },
  scanning: { en: 'Looking for saves…', ru: 'Ищем сейвы…' },
  allGames: { en: 'All games', ru: 'Все игры' },
  openFile: { en: 'Open file…', ru: 'Открыть файл…' },
  pickTitle: { en: 'Choose a save file', ru: 'Выберите файл сохранения' },
  rescan: { en: 'Rescan', ru: 'Искать снова' },
  offline: { en: 'Offline — using the saved catalog', ru: 'Нет сети — используем сохранённый каталог' },
  loadingCatalog: { en: 'Loading the game catalog…', ru: 'Загружаем каталог игр…' },
  catalogError: { en: 'Could not load the game catalog', ru: 'Не удалось загрузить каталог игр' },
  more: { en: (n: number) => `and ${n} more`, ru: (n: number) => `и ещё ${n}` },
  back: { en: '← All saves', ru: '← Все сейвы' },
  opening: { en: 'Opening…', ru: 'Открываем…' },
  noChanges: { en: 'No changes', ru: 'Изменений нет' },
  changes: { en: (n: number) => `Changed: ${n}`, ru: (n: number) => `Изменено: ${n}` },
  reset: { en: 'Reset', ru: 'Сбросить' },
  writeBack: { en: 'Save to game', ru: 'Сохранить в игру' },
  saveAs: { en: 'Save as…', ru: 'Сохранить как…' },
  written: { en: 'Saved. The original is in the backups.', ru: 'Сохранено. Оригинал — в резервных копиях.' },
  savedAs: { en: (p: string) => `Saved a copy: ${p}`, ru: (p: string) => `Копия сохранена: ${p}` },
  closeGame: { en: 'Close the game before saving, otherwise it may overwrite the file.', ru: 'Закройте игру перед сохранением, иначе она может перезаписать файл.' },
  backups: { en: 'Backups', ru: 'Резервные копии' },
  noBackups: { en: 'No backups yet — one is made before every save.', ru: 'Копий пока нет — копия делается перед каждым сохранением.' },
  restore: { en: 'Restore', ru: 'Восстановить' },
  restored: { en: 'Restored. The version before it is backed up too.', ru: 'Восстановлено. Версия до этого тоже сохранена в копиях.' },
  confirmRestore: { en: 'Replace the save with this backup?', ru: 'Заменить сейв этой копией?' },
  showFolder: { en: 'Show folder', ru: 'Показать папку' },
  showFile: { en: 'Show in folder', ru: 'Показать в папке' },
  errors: { en: 'Fix the errors before saving', ru: 'Исправьте ошибки перед сохранением' },
  notThisGame: { en: 'This file does not look like a save of this game.', ru: 'Этот файл не похож на сейв этой игры.' },
  unsavedLeave: { en: 'Discard unsaved changes?', ru: 'Отменить несохранённые изменения?' },
  experimental: { en: 'Experimental module — keep a copy of the original.', ru: 'Экспериментальный модуль — сохраните копию оригинала.' },
  status: { en: { experimental: 'Experimental', beta: 'Beta', stable: 'Stable' }, ru: { experimental: 'Экспериментальный', beta: 'Бета', stable: 'Стабильный' } },
  max: { en: 'Max', ru: 'Макс' },
} as const;

type Dict = typeof dict;
export function ui<K extends keyof Dict>(key: K): Dict[K]['en'] {
  return dict[key][locale] as Dict[K]['en'];
}

export function formatDate(ms: number): string {
  return new Date(ms).toLocaleString(locale, { dateStyle: 'medium', timeStyle: 'short' });
}

export function formatSize(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / 1024 / 1024).toFixed(1)} MB`;
}

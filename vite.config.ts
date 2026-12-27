import { defineConfig } from 'vite';

// Tauri serves the built files; in `tauri dev` it loads the Vite dev server.
export default defineConfig({
  root: 'ui',
  clearScreen: false,
  server: { port: 5173, strictPort: true },
  build: { outDir: '../dist', emptyOutDir: true, target: 'es2022' },
  // The module worker is inlined as a blob: a blob worker inherits the window's CSP,
  // so module code gets no network access (connect-src allows only Tauri IPC).
  worker: { format: 'es' },
});

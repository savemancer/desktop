// Copies the module contract from the public modules repo (savemancer/modules).
// The UI needs only the types and getPath/setPath, so the SDK is vendored, not installed.
//   SDK_DIR=../SaveScan/packages/sdk/src npm run sync-sdk
import { copyFileSync } from 'node:fs';
import { join, resolve } from 'node:path';

const from = resolve(process.env.SDK_DIR ?? '../SaveScan/packages/sdk/src');
const to = resolve(import.meta.dirname, '../ui/src/sdk');
for (const file of ['types.ts', 'path.ts']) {
  copyFileSync(join(from, file), join(to, file));
  console.log(`synced ${file}`);
}

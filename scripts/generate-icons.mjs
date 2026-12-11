import { run } from '@tauri-apps/cli';
import { copyFile, mkdir, mkdtemp, rm } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

const root = join(import.meta.dirname, '..');
const source = join(root, 'public', 'favicon.svg');
const icons = join(root, 'src-tauri', 'icons');
const desktop = ['32x32.png', '128x128.png', '128x128@2x.png', 'icon.ico', 'icon.icns'];

// Tauri also generates mobile and store assets. Keep those out of the project.
const staging = await mkdtemp(join(tmpdir(), 'moddeck-icons-'));
try {
  await run(['icon', source, '--output', staging]);
  await mkdir(icons, { recursive: true });
  for (const name of desktop) {
    await copyFile(join(staging, name), join(icons, name));
  }
  await copyFile(source, join(icons, 'icon.svg'));
} finally {
  await rm(staging, { recursive: true, force: true });
}

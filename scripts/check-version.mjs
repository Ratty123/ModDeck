import { readFileSync } from 'node:fs';

const read = (file) => readFileSync(new URL('../' + file, import.meta.url), 'utf8');
const { version } = JSON.parse(read('package.json'));
if (!/^\d+\.\d+\.\d+(-[a-zA-Z0-9.-]+)?$/.test(version)) {
  throw new Error('Expected a semantic version in package.json');
}

const versions = {
  'tauri.conf.json': JSON.parse(read('src-tauri/tauri.conf.json')).version,
  'Cargo.toml': read('src-tauri/Cargo.toml').match(/^\[package\]\s+name = "moddeck"\s+version = "([^"]+)"/m)?.[1],
  'Cargo.lock': read('src-tauri/Cargo.lock').match(/^name = "moddeck"\s+version = "([^"]+)"/m)?.[1],
};
for (const [file, value] of Object.entries(versions)) {
  if (value !== version) throw new Error(`Expected ${version} in ${file}, found ${value}`);
}

const tag = process.argv[2];
if (tag && tag !== 'v' + version) throw new Error('Release tag does not match package.json');
console.log('ModDeck v' + version);

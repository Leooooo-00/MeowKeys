import fs from 'node:fs';
import path from 'node:path';
import { execFileSync } from 'node:child_process';

const root = process.cwd();
const frontendDir = path.join(root, 'frontend');
const distDir = path.join(root, 'dist');
const checkOnly = process.argv.includes('--check-only');

if (!fs.existsSync(path.join(frontendDir, 'index.html'))) {
  throw new Error('Missing frontend/index.html');
}

const assetsDir = path.join(frontendDir, 'assets');
const jsFiles = fs.readdirSync(assetsDir).filter((f) => f.endsWith('.js'));
for (const file of jsFiles) {
  execFileSync(process.execPath, ['--check', path.join(assetsDir, file)], {
    stdio: 'inherit',
  });
}
console.log(`Syntax-checked ${jsFiles.length} authentic JS modules.`);

if (!checkOnly) {
  fs.rmSync(distDir, { recursive: true, force: true });
  fs.cpSync(frontendDir, distDir, { recursive: true });
  console.log(`Copied authentic frontend -> dist/`);
}

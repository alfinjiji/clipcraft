import { readdir, readFile } from 'node:fs/promises';
import { resolve, relative } from 'node:path';

const root = resolve('.');
const allowed = {
  'project-schema': [],
  'editor-core': ['project-schema'],
  'media-engine': ['project-schema'],
  rendering: ['project-schema', 'editor-core', 'media-engine'],
};
async function walk(dir) {
  const result = [];
  for (const entry of await readdir(dir, { withFileTypes: true })) {
    const path = resolve(dir, entry.name);
    if (entry.isDirectory() && !['node_modules', 'dist'].includes(entry.name))
      result.push(...(await walk(path)));
    else if (/\.tsx?$/.test(entry.name)) result.push(path);
  }
  return result;
}
const failures = [];
for (const file of [...(await walk('packages')), ...(await walk('apps/web/src'))]) {
  const name = relative(root, file);
  const owner = name.startsWith('packages/') ? name.split('/')[1] : 'web';
  const imports = [
    ...(await readFile(file, 'utf8')).matchAll(
      /(?:from\s*|import\s*\(\s*|import\s*)['"]([^'"]+)['"]/g,
    ),
  ].map((match) => match[1]);
  for (const specifier of imports) {
    if (specifier.startsWith('@clipcraft/')) {
      const destination = specifier.slice('@clipcraft/'.length);
      if (destination.includes('/')) failures.push(`${name}: package internal import ${specifier}`);
      if (owner !== 'web' && !allowed[owner]?.includes(destination))
        failures.push(`${name}: forbidden dependency ${specifier}`);
    } else if (
      owner !== 'web' &&
      !specifier.startsWith('.') &&
      !(file.endsWith('.test.ts') && specifier === 'vitest') &&
      !(owner === 'media-engine' && ['mediabunny', '@noble/hashes/sha2.js'].includes(specifier))
    )
      failures.push(`${name}: external dependency ${specifier} in pure contract package`);
    if (specifier.startsWith('.')) {
      const target = relative(root, resolve(file, '..', specifier));
      if (owner !== 'web' && !target.startsWith(`packages/${owner}/`))
        failures.push(`${name}: relative boundary escape`);
      if (owner === 'web' && !target.startsWith('apps/web/src/'))
        failures.push(`${name}: production imports qualification or external files`);
    }
    if (owner === 'web' && specifier === 'mediabunny')
      failures.push(`${name}: qualification library imported by editor`);
  }
}
if (failures.length) {
  console.error(failures.join('\n'));
  process.exitCode = 1;
} else console.log('Package and qualification import boundaries passed.');

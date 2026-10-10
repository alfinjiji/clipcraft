import { readFile, writeFile } from 'node:fs/promises';
const lock = JSON.parse(await readFile('package-lock.json', 'utf8'));
const inventory = [];
for (const [path, entry] of Object.entries(lock.packages)) {
  if (!path.includes('node_modules/') || entry.link) continue;
  const name = path.slice(path.lastIndexOf('node_modules/') + 'node_modules/'.length);
  inventory.push({
    name,
    version: entry.version,
    license: entry.license ?? 'UNDECLARED — inspect package notice',
    scope: entry.dev ? 'development' : 'runtime',
    path,
  });
}
inventory.sort((a, b) => a.name.localeCompare(b.name) || a.version.localeCompare(b.version));
await writeFile(
  'docs/implementation/DEPENDENCY_LICENSES.json',
  JSON.stringify({ source: 'package-lock.json', packages: inventory }, null, 2) + '\n',
);
console.log(
  `Recorded ${inventory.length} exact dependency entries with declared licenses; manual exceptions need review.`,
);

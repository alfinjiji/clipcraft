import { createHash } from 'node:crypto';
import { readFile, readdir, mkdir, writeFile } from 'node:fs/promises';
import { resolve, join } from 'node:path';
import { pathToFileURL } from 'node:url';
import { spawnSync } from 'node:child_process';

export async function dependencyFingerprint(root) {
  const files = ['package.json', 'package-lock.json', '.npmrc', '.nvmrc'];
  for (const parent of ['apps', 'packages'])
    for (const entry of await readdir(join(root, parent), { withFileTypes: true }))
      if (entry.isDirectory()) {
        const path = join(parent, entry.name, 'package.json');
        try {
          await readFile(join(root, path));
          files.push(path);
        } catch (error) {
          if (error.code !== 'ENOENT') throw error;
        }
      }
  const hash = createHash('sha256');
  for (const file of files.sort())
    hash
      .update(file)
      .update('\0')
      .update(await readFile(join(root, file)));
  return hash.digest('hex');
}
export async function synchronizeDependencies(
  root,
  install = () => {
    const result = spawnSync('npm', ['ci'], { cwd: root, stdio: 'inherit' });
    if (result.error || result.status !== 0)
      throw new Error('Locked dependency installation failed.');
  },
) {
  const fingerprint = await dependencyFingerprint(root);
  const marker = join(root, 'node_modules', '.clipcraft-dependencies');
  let previous = '';
  try {
    previous = await readFile(marker, 'utf8');
  } catch (error) {
    if (error.code !== 'ENOENT') throw error;
  }
  if (previous === fingerprint) return false;
  await install();
  await mkdir(join(root, 'node_modules'), { recursive: true });
  await writeFile(marker, fingerprint);
  return true;
}
if (process.argv[1] && pathToFileURL(resolve(process.argv[1])).href === import.meta.url) {
  if (process.argv[2] !== '--mark') throw new Error('Only image-build --mark is supported.');
  await writeFile(
    'node_modules/.clipcraft-dependencies',
    await dependencyFingerprint(process.cwd()),
  );
}

import { lstat, rmdir } from 'node:fs/promises';
// No recursive deletion: nonempty directories and symlinks are always preserved.
for (const path of ['apps/web/dist', 'coverage', 'playwright-report', 'test-results']) {
  try {
    const info = await lstat(path);
    if (!info.isDirectory() || info.isSymbolicLink()) continue;
    await rmdir(path);
    console.log(`Removed empty generated directory: ${path}`);
  } catch (error) {
    if (error.code === 'ENOTEMPTY' || error.code === 'EEXIST')
      console.log(`Preserved nonempty directory: ${path}`);
    else if (error.code !== 'ENOENT') throw error;
  }
}
console.log('Files, dependency volumes and browser projects/media are preserved.');

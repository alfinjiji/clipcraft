import test from 'node:test';
import { setTimeout, clearTimeout } from 'node:timers';
import assert from 'node:assert/strict';
import { mkdtemp, mkdir, readFile, writeFile, rm, symlink, lstat } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { spawn, spawnSync } from 'node:child_process';
import { dependencyFingerprint, synchronizeDependencies } from '../../scripts/docker-deps.mjs';

const root = resolve('.');
async function fixture(t) {
  const directory = await mkdtemp(join(tmpdir(), 'clipcraft-devex-test-'));
  t.after(() => rm(directory, { recursive: true, force: true }));
  await mkdir(join(directory, 'apps/web'), { recursive: true });
  await mkdir(join(directory, 'packages/core'), { recursive: true });
  for (const path of [
    'package.json',
    'package-lock.json',
    'apps/web/package.json',
    'packages/core/package.json',
  ])
    await writeFile(join(directory, path), '{}');
  await writeFile(join(directory, '.npmrc'), 'engine-strict=true');
  await writeFile(join(directory, '.nvmrc'), '24.13.1');
  return directory;
}
test('all Make commands exist and native wrappers invoke real package scripts', async () => {
  const scripts = JSON.parse(await readFile('package.json', 'utf8')).scripts;
  const targets = [
    'help',
    'setup',
    'dev',
    'build',
    'test',
    'test-e2e',
    'lint',
    'typecheck',
    'format-check',
    'check',
    'docker-build',
    'docker-up',
    'docker-down',
    'docker-logs',
    'docker-test',
    'clean',
  ];
  for (const target of targets) {
    const command = spawnSync('make', ['--no-print-directory', '-n', target], { encoding: 'utf8' });
    assert.equal(command.status, 0, command.stderr);
    for (const match of command.stdout.matchAll(/npm run ([a-z0-9:-]+)/g))
      assert.ok(scripts[match[1]], `Unsupported npm script ${match[1]}`);
  }
  const help = spawnSync('make', ['help'], { encoding: 'utf8' });
  assert.equal(help.status, 0);
  for (const target of targets.filter((t) => t !== 'help')) assert.ok(help.stdout.includes(target));
  const check = spawnSync('make', ['-n', 'check'], { encoding: 'utf8' });
  for (const script of ['typecheck', 'lint', 'test', 'build', 'test:e2e'])
    assert.ok(check.stdout.includes(`npm run ${script}`));
  assert.match(check.stdout, /npm run test:e2e:production/);
  assert.match(check.stdout, /node --test tests\/tooling/);
});
test('Make preserves command failure instead of reporting success', () => {
  const failure = spawnSync('make', ['typecheck', 'NPM=/bin/false'], { encoding: 'utf8' });
  assert.notEqual(failure.status, 0);
});
test('dependency cache invalidates on workspace/lock changes and marks only a successful install', async (t) => {
  const directory = await fixture(t);
  let installs = 0;
  const install = async () => {
    installs++;
  };
  assert.equal(await synchronizeDependencies(directory, install), true);
  assert.equal(await synchronizeDependencies(directory, install), false);
  assert.equal(installs, 1);
  const marker = join(directory, 'node_modules/.clipcraft-dependencies');
  const old = await readFile(marker, 'utf8');
  await writeFile(join(directory, 'packages/core/package.json'), '{"version":"2"}');
  assert.notEqual(await dependencyFingerprint(directory), old);
  await assert.rejects(
    synchronizeDependencies(directory, async () => {
      throw new Error('install failed');
    }),
    /install failed/,
  );
  assert.equal(await readFile(marker, 'utf8'), old);
  assert.equal(await synchronizeDependencies(directory, install), true);
  await writeFile(join(directory, 'package-lock.json'), '{"lockfileVersion":3}');
  assert.equal(await synchronizeDependencies(directory, install), true);
  assert.equal(installs, 3);
});
test('clean preserves files, arbitrary user directories and symlink targets', async (t) => {
  const directory = await fixture(t);
  await mkdir(join(directory, 'apps/web/dist'), { recursive: true });
  await mkdir(join(directory, 'coverage'));
  await mkdir(join(directory, 'owned-media'));
  await writeFile(join(directory, 'apps/web/dist/user-file.txt'), 'keep');
  await writeFile(join(directory, 'owned-media/original.txt'), 'keep original');
  await writeFile(join(directory, 'untracked.txt'), 'keep untracked');
  await symlink(join(directory, 'owned-media'), join(directory, 'test-results'));
  const cleaned = spawnSync(process.execPath, [join(root, 'scripts/clean.mjs')], {
    cwd: directory,
    encoding: 'utf8',
  });
  assert.equal(cleaned.status, 0, cleaned.stderr);
  await assert.rejects(lstat(join(directory, 'coverage')), { code: 'ENOENT' });
  assert.equal(await readFile(join(directory, 'apps/web/dist/user-file.txt'), 'utf8'), 'keep');
  assert.equal(
    await readFile(join(directory, 'test-results/original.txt'), 'utf8'),
    'keep original',
  );
  assert.equal(await readFile(join(directory, 'untracked.txt'), 'utf8'), 'keep untracked');
  assert.ok((await lstat(join(directory, 'test-results'))).isSymbolicLink());
});
test('container entrypoint forwards termination to its command process group', async (t) => {
  const directory = await fixture(t);
  await synchronizeDependencies(directory, async () => {});
  const child = spawn(
    process.execPath,
    [
      join(root, 'scripts/docker-entrypoint.mjs'),
      process.execPath,
      '-e',
      "process.on('SIGTERM',()=>{console.log('stopped');process.exit(0)});console.log('ready');setInterval(()=>{},1000)",
    ],
    { cwd: directory, stdio: ['ignore', 'pipe', 'pipe'] },
  );
  t.after(() => child.kill('SIGKILL'));
  let output = '';
  await new Promise((resolve, reject) => {
    const timer = setTimeout(() => reject(new Error('Command never became ready')), 5000);
    child.stdout.on('data', (data) => {
      output += data;
      if (output.includes('ready')) {
        clearTimeout(timer);
        resolve();
      }
    });
    child.once('error', reject);
  });
  const ended = new Promise((resolve, reject) => {
    const timer = setTimeout(() => reject(new Error('Command did not stop gracefully')), 5000);
    child.once('exit', (code) => {
      clearTimeout(timer);
      resolve(code);
    });
  });
  child.kill('SIGTERM');
  assert.equal(await ended, 0);
  assert.match(output, /stopped/);
});
test('Docker toolchain pins agree with native engines and no application schema changes are needed', async () => {
  const docker = await readFile('Dockerfile', 'utf8');
  const version = (await readFile('.nvmrc', 'utf8')).trim();
  const manager = JSON.parse(await readFile('package.json', 'utf8')).packageManager.split('@')[1];
  assert.ok(docker.includes(`node:${version}-bookworm-slim@sha256:`));
  assert.ok(docker.includes(`npm install --global npm@${manager}`));
  assert.match(docker, /USER node/);
  assert.doesNotMatch(docker, /--force|engine-strict=false/);
});

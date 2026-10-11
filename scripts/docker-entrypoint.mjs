import { spawn } from 'node:child_process';
import { synchronizeDependencies } from './docker-deps.mjs';
try {
  await synchronizeDependencies(process.cwd());
  const args = process.argv.slice(2);
  if (!args.length) throw new Error('A container command is required.');
  const child = spawn(args[0], args.slice(1), { stdio: 'inherit', detached: true });
  for (const signal of ['SIGTERM', 'SIGINT'])
    process.on(signal, () => {
      if (child.pid) {
        try {
          process.kill(-child.pid, signal);
        } catch (error) {
          if (error.code !== 'ESRCH') throw error;
        }
      }
    });
  child.on('error', (error) => {
    console.error(error.message);
    process.exitCode = 1;
  });
  child.on('exit', (code, signal) => {
    process.exitCode = code ?? (signal === 'SIGINT' ? 130 : 143);
  });
} catch (error) {
  console.error(error.message);
  process.exitCode = 1;
}

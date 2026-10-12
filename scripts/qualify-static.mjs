// Owned M5 workload through the real UI/worker/export boundaries; preserve M4's default benchmark.
process.env.CLIPCRAFT_M5_QUALIFICATION = '1';
process.env.CLIPCRAFT_EXPORT_REPORT ??= '/tmp/clipcraft-m5-performance.json';
await import('./qualify-export.mjs');

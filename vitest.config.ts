import { defineConfig } from 'vitest/config';
import react from '@vitejs/plugin-react';

export default defineConfig({
  plugins: [react()],
  test: {
    environment: 'jsdom',
    // Bound concurrent jsdom instances on the qualified 8 GiB laptop; preserve test deadlines.
    maxWorkers: 2,
    setupFiles: ['./tests/setup.ts'],
    include: ['apps/**/*.test.{ts,tsx}', 'packages/**/*.test.ts', 'tests/integration/**/*.test.ts'],
    clearMocks: true,
  },
});

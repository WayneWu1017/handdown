import { defineConfig, devices } from '@playwright/test';

// The system Google Chrome is installed. Set E2E_BUNDLED=1 to run with the
// bundled Chromium instead, or E2E_CHANNEL=<name> to pick any other channel.
const bundled = process.env.E2E_BUNDLED === '1' || process.env.E2E_CHANNEL === 'bundled';
const channel = bundled ? undefined : process.env.E2E_CHANNEL || 'chrome';

export default defineConfig({
  testDir: './tests',
  timeout: 30_000,
  expect: { timeout: 7_500 },
  fullyParallel: true,
  workers: 3,
  reporter: [['list']],
  use: {
    baseURL: 'http://127.0.0.1:4372',
    ...(channel ? { channel } : {}),
    trace: 'retain-on-failure',
  },
  projects: [
    {
      name: 'desktop',
      use: { ...devices['Desktop Chrome'], viewport: { width: 1440, height: 900 } },
    },
    {
      name: 'mobile',
      use: {
        ...devices['Desktop Chrome'],
        viewport: { width: 390, height: 844 },
        isMobile: true,
        hasTouch: true,
      },
    },
  ],
  webServer: {
    command: 'npm run preview -- --host 127.0.0.1 --port 4372',
    url: 'http://127.0.0.1:4372',
    reuseExistingServer: false,
    timeout: 120_000,
  },
});

const { defineConfig, devices } = require('@playwright/test');

// PORT / DIST_DIR / BASE_PATH 由 server.js 讀取（說明見該檔開頭）。
// PW_CHANNEL 改用系統已安裝的瀏覽器，不必下載 Playwright 的 Chromium，例如：
//   PW_CHANNEL=msedge npx playwright test --project=chromium
const port = process.env.PORT || 3000;
const basePath = `/${process.env.BASE_PATH || ''}/`.replace(/\/+/g, '/');
// 127.0.0.1 而非 localhost：server.js 只聽 IPv4，localhost 可能先解析成 ::1
const baseURL = `http://127.0.0.1:${port}${basePath}`;

module.exports = defineConfig({
  testDir: './tests',
  fullyParallel: true,
  /* Fail the build on CI if you accidentally left test.only in the source code. */
  forbidOnly: !!process.env.CI,
  /* Retry on CI only */
  retries: process.env.CI ? 2 : 0,
  /* Opt out of parallel tests on CI. */
  workers: process.env.CI ? 1 : undefined,
  reporter: process.env.CI ? [['list'], ['html', { open: 'never' }]] : 'list',
  use: {
    /* 測試一律用 page.goto('./')，才會落在 basePath 底下 */
    baseURL,
    locale: 'zh-TW',
    /* sw.spec.js 以外的測試不需要 service worker，擋掉才不會互相干擾 */
    serviceWorkers: 'block',
    trace: 'on-first-retry',
  },

  projects: [
    {
      name: 'chromium',
      use: { ...devices['Desktop Chrome'], channel: process.env.PW_CHANNEL || undefined },
    },
    {
      name: 'firefox',
      use: { ...devices['Desktop Firefox'] },
    },
    {
      name: 'webkit',
      use: { ...devices['Desktop Safari'] },
    },
  ],

  webServer: {
    command: 'node server.js',
    url: baseURL,
    /* 指定 DIST_DIR 時不沿用已在跑的伺服器：它供應的可能是另一份輸出 */
    reuseExistingServer: !process.env.CI && !process.env.DIST_DIR,
    stdout: 'ignore',
    stderr: 'pipe',
  },
});

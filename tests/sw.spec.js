// Service worker：離線可用、會更新、不碰同來源其他網站的快取
const { test, expect } = require('./app');

test.use({ serviceWorkers: 'allow' });
// 只在 Chromium 驗證：另外兩個瀏覽器在 Playwright 裡無法可靠地離線測試
test.skip(({ browserName }) => browserName !== 'chromium');

const HASHED = /-[0-9a-f]{16}(_bg)?\.(js|css|wasm)$/;

/** 等 worker 接手頁面，且本程式的快取已齊全 */
async function ready(app) {
  await app.page.evaluate(() => navigator.serviceWorker.ready);
  await expect.poll(() => app.page.evaluate(() => !!navigator.serviceWorker.controller)).toBe(true);
}

const cacheNames = (app) => app.page.evaluate(() => caches.keys());

const cachedPaths = (app) => app.page.evaluate(async () => {
  const name = (await caches.keys()).find((key) => key.startsWith('medgen-cache-'));
  const keys = await (await caches.open(name)).keys();
  return keys.map((request) => new URL(request.url).pathname);
});

test('造訪一次之後就能離線開啟', async ({ app, context }) => {
  await app.open();
  await ready(app);
  expect((await cachedPaths(app)).filter((path) => HASHED.test(path))).toHaveLength(3);
  await context.setOffline(true);
  await app.page.reload();
  await expect(app.name).toBeVisible();
});

test('只清除自己的舊快取，保留其他網站的', async ({ app }) => {
  // 先在同來源、但沒有註冊 worker 的網址上準備快取
  await app.page.goto('./manifest.json');
  await app.page.evaluate(async () => {
    for (const name of ['other-site-v1', 'medgen-cache-v5']) {
      await (await caches.open(name)).put('/x', new Response(name));
    }
  });
  await app.open();
  await ready(app);
  await expect.poll(() => cacheNames(app)).not.toContain('medgen-cache-v5');
  expect(await cacheNames(app)).toContain('other-site-v1');
});

test('沒有雜湊的檔案以網路為準，已不使用的雜湊資源會清掉', async ({ app }) => {
  await app.open();
  await ready(app);
  await app.page.evaluate(async () => {
    const name = (await caches.keys()).find((key) => key.startsWith('medgen-cache-'));
    const cache = await caches.open(name);
    await cache.put('register-sw.js', new Response('/* 舊版 */'));
    await cache.put('old-0123456789abcdef.js', new Response('/* 前一版 */'));
  });
  await app.page.reload();
  await expect(app.name).toBeVisible();
  expect(await app.page.evaluate(() => fetch('register-sw.js').then((r) => r.text()))).not.toContain('/* 舊版 */');
  await expect.poll(async () => (await cachedPaths(app)).filter((path) => HASHED.test(path)).length).toBe(3);
  expect((await cachedPaths(app)).join()).not.toContain('old-0123456789abcdef.js');
});

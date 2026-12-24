// 版面與無障礙
const fs = require('fs');
const { test, expect } = require('./app');

const AXE = fs.readFileSync(require.resolve('axe-core/axe.min.js'), 'utf8');

/** 用 evaluate 注入：addScriptTag 會被本程式的 CSP 擋下（本來就該擋）。 */
async function seriousViolations(page) {
  // 進場動畫中的元素是半透明的，對比會算錯
  await page.evaluate(() => Promise.all(document.getAnimations().map((a) => a.finished.catch(() => null))));
  await page.evaluate(AXE);
  return page.evaluate(async () => {
    const { violations } = await window.axe.run();
    return violations
      .filter((v) => v.impact === 'serious' || v.impact === 'critical')
      .flatMap((v) => v.nodes.map((n) => `${v.id} ${n.target} — ${(n.any[0] || n.all[0] || n.none[0] || {}).message}`));
  });
}

const CASE = { name: '王小明', category: '護理師(護士)', items: ['機構變更', '到期換發'] };

test.describe('1536×730（1080p、125% 縮放）', () => {
  test.use({ viewport: { width: 1536, height: 730 } });

  test('填滿後整頁不必捲動', async ({ app }) => {
    await app.open();
    await app.fill(CASE);
    await expect(app.status).toHaveClass(/clip-copied/);
    await expect(app.docs).toHaveCount(10);
    const { height, width } = await app.page.evaluate(() => ({
      height: document.documentElement.scrollHeight,
      width: document.documentElement.scrollWidth,
    }));
    expect(height).toBeLessThanOrEqual(730);
    expect(width).toBeLessThanOrEqual(1536);
  });

  test('主畫面沒有嚴重的無障礙問題', async ({ app }) => {
    await app.open();
    expect(await seriousViolations(app.page), '空白表單').toEqual([]);
    await app.fill(CASE);
    await expect(app.status).toHaveClass(/clip-copied/);
    await app.docs.nth(0).click();
    await app.page.locator('#historyBtn').click();
    await expect(app.page.locator('.history-item')).toHaveCount(1);
    expect(await seriousViolations(app.page), '填完、展開複製紀錄').toEqual([]);
  });

  test('編輯對話框沒有嚴重的無障礙問題', async ({ app }) => {
    await app.open();
    await app.page.locator('#categoryCard .edit-btn').click();
    await expect(app.sheet).toBeVisible();
    expect(await seriousViolations(app.page)).toEqual([]);
  });

  test('教學沒有嚴重的無障礙問題', async ({ app }) => {
    await app.open({});
    await expect(app.tour).toBeVisible();
    expect(await seriousViolations(app.page)).toEqual([]);
  });
});

for (const width of [320, 375, 1000, 1536]) {
  test(`寬 ${width}px：不左右捲動，按鈕至少 24×24`, async ({ app }) => {
    await app.page.setViewportSize({ width, height: 740 });
    await app.open();
    await app.fill(CASE);
    await expect(app.page.locator('.clip-copied').first()).toBeAttached();
    const { overflow, small } = await app.page.evaluate(() => ({
      overflow: document.documentElement.scrollWidth - window.innerWidth,
      small: [...document.querySelectorAll('button')]
        .map((b) => ({ b, r: b.getBoundingClientRect() }))
        // 進場動畫可能讓尺寸差不到 1px，用 offset* 取未縮放的大小
        .filter(({ b, r }) => r.width && (b.offsetWidth < 24 || b.offsetHeight < 24))
        .map(({ b }) => `${b.className} ${b.offsetWidth}×${b.offsetHeight}`),
    }));
    expect(overflow).toBeLessThanOrEqual(0);
    expect(small).toEqual([]);
  });
}

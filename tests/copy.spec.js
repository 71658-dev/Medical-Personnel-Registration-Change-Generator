// 自動複製、剪貼簿狀態與複製紀錄
const { test, expect, SEEN, AUTO_COPY_WAIT } = require('./app');

const DONE = { name: '王小明', category: '醫師', items: ['停業登記'] };

test('三項填完就自動複製，並留下一筆紀錄', async ({ app }) => {
  await app.open();
  await app.fill(DONE);
  await app.expectClipboard('王小明申辦醫師停業登記');
  await expect(app.status).toHaveClass(/clip-copied/);
  await expect(app.page.locator('#desktopCopyBtn')).toHaveCount(0);
  expect(await app.historyTexts()).toEqual(['王小明申辦醫師停業登記']);
});

test('尚未填完時不寫入剪貼簿', async ({ app }) => {
  await app.open();
  await app.fill({ name: '王小明', category: '醫師' });
  await app.page.waitForTimeout(AUTO_COPY_WAIT);
  expect(await app.copies()).toEqual([]);
  expect(await app.historyTexts()).toEqual([]);
});

test('輸入姓名途中停頓，只留下最後完整姓名的一筆紀錄', async ({ app }) => {
  await app.open();
  await app.fill({ category: '醫師', items: ['停業登記'] });
  await app.name.click();
  for (const char of '王小明') {
    await app.page.keyboard.type(char);
    await app.page.waitForTimeout(AUTO_COPY_WAIT);
  }
  await app.expectClipboard('王小明申辦醫師停業登記');
  expect(await app.historyTexts()).toEqual(['王小明申辦醫師停業登記']);
});

test('注音組字中的內容不進剪貼簿，也不存檔', async ({ app, browserName }) => {
  test.skip(browserName !== 'chromium', '組字只能透過 CDP 模擬');
  await app.open();
  await app.fill({ category: '醫師', items: ['停業登記'] });
  await app.name.click();

  const cdp = await app.page.context().newCDPSession(app.page);
  await cdp.send('Input.imeSetComposition', { text: 'ㄨㄤ', selectionStart: 2, selectionEnd: 2 });
  await app.page.waitForTimeout(AUTO_COPY_WAIT);
  expect(await app.copies()).toEqual([]);
  expect(await app.page.evaluate(() => JSON.stringify({ ...localStorage }))).not.toContain('ㄨㄤ');

  await cdp.send('Input.insertText', { text: '王' });
  await app.expectClipboard('王申辦醫師停業登記');
  await expect(app.name).toHaveValue('王');
  expect((await app.copies()).join()).not.toContain('ㄨㄤ');
});

test('複製舊紀錄後，狀態說明剪貼簿不是目前這一筆，並提供複製主旨按鈕', async ({ app }) => {
  await app.open();
  await app.fill({ name: '甲一', category: '醫師', items: ['停業登記'] });
  await app.expectClipboard('甲一申辦醫師停業登記');
  await app.name.fill('乙二');
  await app.expectClipboard('乙二申辦醫師停業登記');

  await app.page.locator('#historyBtn').click();
  await app.page.locator('.history-item', { hasText: '甲一' }).click();
  await app.expectClipboard('甲一申辦醫師停業登記');
  await expect(app.status).toHaveClass(/clip-other/);
  await expect(app.status).not.toContainText('正在複製');

  const button = app.page.locator('#desktopCopyBtn');
  await expect(button).toContainText('複製主旨');
  // 不會自己把使用者剛選的舊紀錄蓋掉
  await app.page.waitForTimeout(AUTO_COPY_WAIT);
  expect((await app.copies()).at(-1)).toBe('甲一申辦醫師停業登記');

  await button.click();
  await app.expectClipboard('乙二申辦醫師停業登記');
  await expect(app.status).toHaveClass(/clip-copied/);
});

test('瀏覽器拒絕自動複製時才出現複製按鈕', async ({ app }) => {
  await app.open();
  await app.refuseClipboard();
  await app.fill(DONE);
  await expect(app.status).toHaveClass(/clip-failed/);
  await app.refuseClipboard(false);
  await app.page.locator('#desktopCopyBtn').click();
  await app.expectClipboard('王小明申辦醫師停業登記');
  await expect(app.status).toHaveClass(/clip-copied/);
});

test('昨天的紀錄載入後就不見了，今天的留著', async ({ app }) => {
  const now = Date.now();
  await app.open({
    ...SEEN,
    medgen_history: [
      { text: '今天人申辦醫師停業登記', time: now },
      { text: '昨天人申辦醫師停業登記', time: now - 24 * 60 * 60 * 1000 },
    ],
  });
  await app.page.locator('#historyBtn').click();
  await expect(app.page.locator('.history-item')).toHaveText([/今天人/]);
  // 不只是沒顯示：姓名是個資，要真的從瀏覽器刪掉
  expect(await app.page.evaluate(() => JSON.stringify({ ...localStorage }))).not.toContain('昨天人');
});

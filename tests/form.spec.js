// 表單：類別、項目、應備文件、最近使用姓名
const { test, expect, SEEN } = require('./app');

test('改選類別時保留已勾選的項目', async ({ app }) => {
  await app.open();
  await app.fill({ name: '甲一', category: '醫師', items: ['停業登記', '機構變更'] });
  await app.category('醫師').click();
  await expect(app.page.locator('#itemsCard .item-btn.selected')).toHaveCount(2);
  await app.category('藥師').click();
  await expect(app.page.locator('#itemsCard .item-btn.selected')).toHaveCount(2);
  await expect(app.output).toContainText('藥師');
});

test('項目依清單順序輸出，與勾選先後無關', async ({ app }) => {
  await app.open();
  await app.fill({ name: '甲一', category: '醫師', items: ['停業登記', '機構變更'] });
  const inListOrder = await app.output.innerText();
  await app.item('停業登記').click();
  await app.item('停業登記').click();
  await expect(app.output).toHaveText(inListOrder);
  expect(inListOrder.indexOf('停業')).toBeLessThan(inListOrder.indexOf('機構變更'));
});

test('換下一位申請人時清掉應備文件的勾選', async ({ app }) => {
  await app.open();
  await app.fill({ name: '甲一', category: '醫師', items: ['停業登記'] });
  await app.expectClipboard('甲一申辦醫師停業登記');
  await app.docs.nth(0).click();
  await app.docs.nth(1).click();
  await expect(app.docsTicked).toHaveCount(2);

  await app.page.locator('.name-clear').click();
  await app.name.pressSequentially('乙二');
  await app.expectClipboard('乙二申辦醫師停業登記');
  await expect(app.docs).not.toHaveCount(0);
  await expect(app.docsTicked).toHaveCount(0);
});

test('只是改錯字時保留應備文件的勾選', async ({ app }) => {
  await app.open();
  await app.fill({ name: '王小名', category: '醫師', items: ['停業登記'] });
  await app.expectClipboard('王小名申辦醫師停業登記');
  await app.docs.nth(0).click();
  await app.docs.nth(1).click();

  await app.name.press('End');
  await app.name.press('Backspace');
  await app.name.pressSequentially('明');
  await app.expectClipboard('王小明申辦醫師停業登記');
  await expect(app.docsTicked).toHaveCount(2);
});

test('最近使用姓名可用 ↓ 與 Enter 選取', async ({ app }) => {
  await app.open({
    ...SEEN,
    medgen_history: [
      { text: '陳小明申辦醫師停業登記', time: Date.now() },
      { text: '林大華申辦藥師停業登記', time: Date.now() },
    ],
  });
  // 載入時程式自動聚焦姓名欄，不會展開選單；先移開再點回來
  await app.name.blur();
  await app.name.click();
  const options = app.page.locator('.name-suggestion-item');
  await expect(options).toHaveCount(2);

  await app.name.press('ArrowDown');
  await expect(options.nth(0)).toHaveAttribute('aria-selected', 'true');
  await app.name.press('ArrowDown');
  await expect(options.nth(1)).toHaveAttribute('aria-selected', 'true');
  await app.name.press('Enter');
  await expect(app.name).toHaveValue('林大華');
  await expect(options).toHaveCount(0);
});

test('清除重填可以復原', async ({ app }) => {
  await app.open();
  await app.fill({ name: '王小明', category: '醫師', items: ['停業登記'] });
  await app.page.locator('#resetBtn').click();
  await expect(app.name).toHaveValue('');
  await app.page.locator('.toast-undo').click();
  await expect(app.name).toHaveValue('王小明');
  await expect(app.output).toHaveText('王小明申辦醫師停業登記');
});

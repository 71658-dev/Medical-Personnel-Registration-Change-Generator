// 編輯選項的對話框
const { test, expect } = require('./app');

test.beforeEach(async ({ app }) => {
  await app.open();
  await app.page.locator('#itemsCard .edit-btn').click();
  await expect(app.sheet).toBeVisible();
});

const firstRow = (app) => app.sheet.locator('.editor-rows .editor-input').first();
const confirmBar = (app) => app.sheet.locator('.editor-confirm');

test('沒有修改時直接關閉', async ({ app }) => {
  await app.page.keyboard.press('Escape');
  await expect(app.sheet).toHaveCount(0);
});

test('有修改時先詢問；繼續編輯會保留內容，放棄才關閉', async ({ app }) => {
  const original = await firstRow(app).inputValue();
  await firstRow(app).fill('改過的名稱');

  await app.page.keyboard.press('Escape');
  await expect(confirmBar(app)).toBeVisible();
  await expect(app.sheet).toBeVisible();

  await confirmBar(app).getByRole('button', { name: '繼續編輯' }).click();
  await expect(confirmBar(app)).toHaveCount(0);
  await expect(firstRow(app)).toHaveValue('改過的名稱');

  await app.page.keyboard.press('Escape');
  await confirmBar(app).getByRole('button', { name: '放棄修改' }).click();
  await expect(app.sheet).toHaveCount(0);
  await expect(app.page.locator('#itemsCard')).not.toContainText('改過的名稱');

  await app.page.locator('#itemsCard .edit-btn').click();
  await expect(firstRow(app)).toHaveValue(original);
});

test('儲存後選項與瀏覽器裡的清單都更新', async ({ app }) => {
  await firstRow(app).fill('改過的名稱');
  await app.sheet.getByRole('button', { name: '儲存' }).click();
  await expect(app.sheet).toHaveCount(0);
  await expect(app.item('改過的名稱')).toBeVisible();
  expect((await app.stored('medgen_items'))[0].label).toBe('改過的名稱');
});

test('Tab 與 Shift+Tab 都留在對話框內', async ({ app }) => {
  const inside = () => app.page.evaluate(() => !!document.activeElement.closest('.editor-sheet'));
  const count = await app.sheet.locator('button:enabled, input:enabled, select:enabled').count();
  await expect.poll(inside).toBe(true);
  for (const key of ['Tab', 'Shift+Tab']) {
    // 多走幾步，確定有繞過頭尾
    for (let i = 0; i < count + 3; i++) {
      await app.page.keyboard.press(key);
      expect(await inside(), `第 ${i + 1} 次 ${key}`).toBe(true);
    }
  }
});

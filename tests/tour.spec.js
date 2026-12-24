// 操作教學
const { test, expect } = require('./app');

test('首次造訪自動開啟；在「上一步」按 Enter 會回到上一步', async ({ app }) => {
  await app.open({});
  const progress = app.tour.locator('.tutorial-progress');
  await expect(progress).toHaveText(/^1 \//);
  await app.tour.getByRole('button', { name: '下一步' }).or(app.tour.locator('.btn-primary')).first().click();
  await expect(progress).toHaveText(/^2 \//);
  await app.page.keyboard.press('ArrowRight');
  await expect(progress).toHaveText(/^3 \//);

  await app.tour.getByRole('button', { name: '上一步' }).focus();
  await app.page.keyboard.press('Enter');
  await expect(progress).toHaveText(/^2 \//);
});

test('在「下一步」按一次 Enter 只前進一步', async ({ app }) => {
  await app.open({});
  await app.tour.locator('.btn-primary').focus();
  await app.page.keyboard.press('Enter');
  await expect(app.tour.locator('.tutorial-progress')).toHaveText(/^2 \//);
  await app.page.waitForTimeout(300);
  await expect(app.tour.locator('.tutorial-progress')).toHaveText(/^2 \//);
});

test('跳過後表單是空的，示範內容不進剪貼簿，下次不再自動開啟', async ({ app }) => {
  await app.open({});
  await app.tour.locator('.btn-primary').click();
  await expect(app.name).toHaveValue('王小明'); // 自動示範
  await app.page.keyboard.press('Escape');
  await expect(app.tour).toHaveCount(0);
  await expect(app.name).toHaveValue('');
  expect(await app.copies()).toEqual([]);

  await app.page.reload();
  await expect(app.name).toBeVisible();
  await expect(app.tour).toHaveCount(0);
});

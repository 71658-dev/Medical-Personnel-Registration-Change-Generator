// 共用的測試夾具。
//
// 剪貼簿：同一個瀏覽器的分頁共用系統剪貼簿，平行測試會互相覆蓋，所以每頁各自
// 換成假的 navigator.clipboard，寫入內容依序記在 window.__clipboard。
//
// 每個測試結束時都會檢查：頁面沒有未攔截的錯誤，也沒有任何 CSP 違規。
const base = require('@playwright/test');

const { expect } = base;

// 自動複製的等待時間（AUTO_COPY_DELAY_MS = 600）再加上餘裕。只用在
// 「等這麼久也不該發生」的斷言；等得到的東西一律用 expect 輪詢。
const AUTO_COPY_WAIT = 1000;

// 已看過教學與提示的使用者
const SEEN = {
  medgen_tutorial_seen: true,
  medgen_history_coach_seen: true,
  medgen_autocopy_coach_seen: true,
};

class App {
  constructor(page) {
    this.page = page;
    this.name = page.locator('#applicantName');
    this.output = page.locator('#outputResult');
    this.status = page.locator('#clipStatus');
    this.docs = page.locator('#docsCard .doc-item');
    this.docsTicked = page.locator('#docsCard .doc-item.checked');
    this.sheet = page.locator('.editor-sheet');
    this.tour = page.locator('.tutorial-panel');
  }

  /** 開啟程式。storage 是首次載入前 localStorage 的內容，重新載入時不會再寫。 */
  async open(storage = SEEN) {
    await this.page.addInitScript((entries) => {
      if (sessionStorage.getItem('__seeded')) return;
      sessionStorage.setItem('__seeded', '1');
      for (const [key, value] of Object.entries(entries)) localStorage.setItem(key, JSON.stringify(value));
    }, storage);
    await this.page.goto('./');
    await expect(this.name).toBeVisible({ timeout: 15_000 });
  }

  /** 以完整名稱選取，避免「醫師」選到「牙醫師」。 */
  category(label) {
    return this.page.locator('#categoryCard').getByRole('radio', { name: label, exact: true });
  }

  item(label) {
    return this.page.locator('#itemsCard .item-btn', { has: this.page.locator('.item-label', { hasText: label }) });
  }

  async fill({ name, category, items = [] }) {
    if (name !== undefined) await this.name.fill(name);
    if (category) await this.category(category).click();
    for (const label of items) await this.item(label).click();
  }

  copies() {
    return this.page.evaluate(() => window.__clipboard);
  }

  /** 等到剪貼簿最後一次寫入的內容是 text。 */
  async expectClipboard(text) {
    await expect.poll(async () => (await this.copies()).at(-1)).toBe(text);
  }

  refuseClipboard(refuse = true) {
    return this.page.evaluate((r) => { window.__clipboardRefuses = r; }, refuse);
  }

  async stored(key) {
    return JSON.parse(await this.page.evaluate((k) => localStorage.getItem(k), key));
  }

  async historyTexts() {
    return ((await this.stored('medgen_history')) || []).map((entry) => entry.text);
  }
}

const test = base.test.extend({
  page: async ({ page }, use) => {
    const problems = [];
    page.on('pageerror', (error) => problems.push(`pageerror: ${error.message}`));
    page.on('console', (message) => {
      if (/Content Security Policy|panicked at/i.test(message.text())) problems.push(message.text());
    });
    await page.addInitScript(() => {
      window.__clipboard = [];
      window.__clipboardRefuses = false;
      Object.defineProperty(navigator, 'clipboard', {
        configurable: true,
        value: {
          writeText(text) {
            if (window.__clipboardRefuses) return Promise.reject(new DOMException('refused', 'NotAllowedError'));
            window.__clipboard.push(text);
            return Promise.resolve();
          },
        },
      });
    });
    await use(page);
    expect(problems, '頁面不應有錯誤或 CSP 違規').toEqual([]);
  },
  app: async ({ page }, use) => {
    await use(new App(page));
  },
});

module.exports = { test, expect, App, SEEN, AUTO_COPY_WAIT };

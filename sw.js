// ═══════════════════════════════════════════════════
// Service Worker — 醫事人員執業異動文字產生器
// 策略（依檔名有沒有內容雜湊區分）：
//   • 檔名帶雜湊（index-<hash>.js、*_bg.wasm、style-<hash>.css）→ Cache First
//     內容變了檔名就會變，命中即為正確版本。
//   • 其餘（index.html、register-sw.js、manifest.json、favicon.ico、icons/）
//     → Network First，離線才用快取。這些檔名永遠不變，若走 Cache First，
//     部署新版後使用者會一直拿到舊檔。
// 註冊來源：register-sw.js
// ═══════════════════════════════════════════════════

// 快取版本號（預快取清單或策略改變時遞增）
const CACHE_VERSION = 'v6';
// GitHub Pages 的同一個來源（*.github.io）還有別的網站，Cache Storage 是共用的：
// 只認這個前綴，刪除與查詢都不得碰到別人的快取。
const CACHE_PREFIX = 'medgen-cache-';
const CACHE_NAME = `${CACHE_PREFIX}${CACHE_VERSION}`;
// WARM_CACHE 單次訊息最多補快取的網址數
const WARM_CACHE_MAX_URLS = 50;

const SCOPE = self.registration.scope;
const SHELL_URL = new URL('index.html', SCOPE).href;

// 預快取的核心資源。帶雜湊的資源不必列：安裝時由 updateShell 從
// index.html 裡找出來一起快取。
const PRECACHE_URLS = [
    'favicon.ico',
    'manifest.json',
    'register-sw.js',
    'icons/icon-192.png',
    'icons/icon-512.png'
].map(path => new URL(path, SCOPE).href);

// Trunk 的檔名格式：<name>-<16 位 hex>.js / <name>-<16 位 hex>_bg.wasm
const HASHED_FILE = /-[0-9a-f]{16}(?:_bg)?\.(?:js|css|wasm)$/;
const HASHED_REF = /[^\s"'()<>=]*-[0-9a-f]{16}(?:_bg)?\.(?:js|css|wasm)/g;

const isHashed = url => HASHED_FILE.test(new URL(url).pathname);
const isCacheable = response => !!response && response.status === 200 && response.type === 'basic';

/** 把 index.html 換成 response 這一版，並清掉前一版的雜湊資源。
 *  順序很重要：新版資源「全部」入庫後才換 index.html、才刪舊檔。中途失敗就
 *  整組維持舊版，離線時拿到的 index.html 與資源永遠是同一版。 */
async function updateShell(response) {
    const html = await response.clone().text();
    const wanted = new Set(
        (html.match(HASHED_REF) || [])
            .map(ref => new URL(ref, SHELL_URL).href)
            .filter(url => url.startsWith(SCOPE))
    );
    // 一個雜湊資源都沒有，表示拿到的不是本程式的 index.html（例如錯誤頁）
    if (!wanted.size) return;

    const cache = await caches.open(CACHE_NAME);
    await Promise.all([...wanted].map(async url => {
        if (!(await cache.match(url))) await cache.add(url);
    }));
    await cache.put(SHELL_URL, response);

    const stale = (await cache.keys())
        .filter(request => isHashed(request.url) && !wanted.has(request.url));
    await Promise.all(stale.map(request => cache.delete(request)));
}

// ─── Install Event ───
// 任何一項失敗就不安裝，下次造訪再試；舊版 worker 與快取原封不動。
self.addEventListener('install', event => {
    event.waitUntil((async () => {
        const cache = await caches.open(CACHE_NAME);
        const [shell] = await Promise.all([
            fetch(SHELL_URL, { cache: 'no-cache' }),
            cache.addAll(PRECACHE_URLS)
        ]);
        if (!isCacheable(shell)) throw new Error(`index.html: HTTP ${shell.status}`);
        await updateShell(shell);
        await self.skipWaiting(); // 立即啟用新版本
    })());
});

// ─── Activate Event ───
// 清除本程式的舊版快取（只限自己的前綴，見 CACHE_PREFIX）
self.addEventListener('activate', event => {
    event.waitUntil((async () => {
        const keys = await caches.keys();
        await Promise.all(
            keys.filter(key => key.startsWith(CACHE_PREFIX) && key !== CACHE_NAME)
                .map(key => caches.delete(key))
        );
        await self.clients.claim(); // 立即控制所有頁面
    })());
});

// ─── Message Event ───
// 首次載入時，頁面的請求早於 service worker 取得控制權而未被攔截。
// 由頁面回報實際載入的 URL 後在此補快取，使用者不必重新整理就能離線使用。
self.addEventListener('message', event => {
    const data = event.data;
    if (!data || data.type !== 'WARM_CACHE' || !Array.isArray(data.urls)) return;

    // 只收本程式範圍內的網址，並限制筆數：訊息內容不可盡信，
    // 不能讓頁面端把任意網址塞進快取。
    const urls = data.urls
        .filter(url => typeof url === 'string' && url.startsWith(SCOPE))
        .slice(0, WARM_CACHE_MAX_URLS);

    event.waitUntil((async () => {
        const cache = await caches.open(CACHE_NAME);
        // 已在快取中就跳過；個別失敗不影響其他資源
        await Promise.all(urls.map(async url => {
            if (!(await cache.match(url))) await cache.add(url).catch(() => null);
        }));
    })());
});

// ─── Fetch Event ───
self.addEventListener('fetch', event => {
    const { request } = event;
    if (request.method !== 'GET') return;
    // 跨來源、或同來源但屬於別的網站：不經手
    if (!request.url.startsWith(SCOPE)) return;

    if (request.mode === 'navigate') {
        event.respondWith(handleNavigation(event));
    } else if (isHashed(request.url)) {
        event.respondWith(cacheFirst(event));
    } else {
        event.respondWith(networkFirst(event));
    }
});

async function handleNavigation(event) {
    try {
        const response = await fetch(event.request);
        const { origin, pathname } = new URL(event.request.url);
        const page = origin + pathname;
        // 只有程式本身的網址才更新 app shell；直接開啟圖示之類的不算
        if (isCacheable(response) && (page === SCOPE || page === SHELL_URL)) {
            event.waitUntil(updateShell(response.clone()).catch(() => null));
        }
        return response;
    } catch (error) {
        const cache = await caches.open(CACHE_NAME);
        const shell = await cache.match(SHELL_URL);
        if (shell) return shell;
        throw error;
    }
}

async function cacheFirst(event) {
    const cache = await caches.open(CACHE_NAME);
    const cached = await cache.match(event.request);
    return cached || fetchAndStore(event, cache);
}

async function networkFirst(event) {
    const cache = await caches.open(CACHE_NAME);
    try {
        return await fetchAndStore(event, cache);
    } catch (error) {
        const cached = await cache.match(event.request);
        if (cached) return cached;
        throw error;
    }
}

async function fetchAndStore(event, cache) {
    const response = await fetch(event.request);
    if (isCacheable(response)) {
        event.waitUntil(cache.put(event.request, response.clone()).catch(() => null));
    }
    return response;
}

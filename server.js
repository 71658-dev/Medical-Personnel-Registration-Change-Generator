// 本機測試伺服器：只供應建置輸出，供 Playwright 與 `npm run serve` 使用。
//   PORT       連接埠，預設 3000
//   DIST_DIR   要供應的目錄，預設 ./dist（可指到別處的建置輸出）
//   BASE_PATH  子路徑，預設 /。用 trunk --public-url /repo/ 建置的輸出要設成
//              /repo/，才會跟 GitHub Pages 上的網址一致
const http = require('http');
const fs = require('fs');
const path = require('path');

const PORT = process.env.PORT || 3000;
const DIST_DIR = path.resolve(__dirname, process.env.DIST_DIR || 'dist');
// 頭尾都補上 /，"repo"、"/repo"、"/repo/" 皆可
const BASE_PATH = `/${process.env.BASE_PATH || ''}/`.replace(/\/+/g, '/');

const MIME_TYPES = {
  '.html': 'text/html; charset=utf-8',
  '.css': 'text/css; charset=utf-8',
  '.js': 'text/javascript; charset=utf-8',
  '.json': 'application/json; charset=utf-8',
  // 少了這個，瀏覽器無法串流編譯 WASM，會退回較慢的路徑並在 console 警告
  '.wasm': 'application/wasm',
  '.png': 'image/png',
  '.jpg': 'image/jpeg',
  '.gif': 'image/gif',
  '.svg': 'image/svg+xml',
  '.ico': 'image/x-icon',
};

function sendText(res, status, text) {
  res.writeHead(status, { 'Content-Type': 'text/plain; charset=utf-8' });
  res.end(text);
}

const server = http.createServer((req, res) => {
  const urlPath = req.url.split('?')[0];
  if (!urlPath.startsWith(BASE_PATH)) {
    sendText(res, 404, '404 Not Found');
    return;
  }
  const filePath = path.join(DIST_DIR, urlPath.slice(BASE_PATH.length) || 'index.html');

  // Verify the file is within the dist directory
  // (compare with a trailing separator, or a sibling like dist-old/ would pass)
  if (!filePath.startsWith(DIST_DIR + path.sep)) {
    sendText(res, 403, 'Access Denied');
    return;
  }

  fs.stat(filePath, (err, stats) => {
    if (err || !stats.isFile()) {
      sendText(res, 404, '404 Not Found');
      return;
    }

    const contentType = MIME_TYPES[path.extname(filePath).toLowerCase()] || 'application/octet-stream';
    const stream = fs.createReadStream(filePath);
    stream.once('open', () => {
      res.writeHead(200, { 'Content-Type': contentType });
      stream.pipe(res);
    });
    stream.on('error', (streamErr) => {
      console.error(streamErr);
      if (res.headersSent) res.destroy();
      else sendText(res, 500, 'Internal Server Error');
    });
  });
});

// Loopback only: this is a local test server, not something for the LAN.
server.listen(PORT, '127.0.0.1', () => {
  console.log(`Serving ${DIST_DIR} at http://localhost:${PORT}${BASE_PATH}`);
});

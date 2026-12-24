// ═══════════════════════════════════════════════════
// 把建置後 index.html 的 inline <script> 以 sha256 寫進 CSP
//
//   node scripts/csp-hash.js                    Trunk post_build hook（讀 TRUNK_STAGING_DIR）
//   node scripts/csp-hash.js dist/index.html    手動改寫指定檔案
//   node scripts/csp-hash.js --check <檔案>     只驗證、不改寫（CI 部署前把關）
//
// 任何一段 script 沒被 CSP 涵蓋就以非 0 結束，讓建置失敗。
//
// `trunk serve` 例外：它注入的自動重新載入 script 帶有
// {{__TRUNK_ADDRESS__}} 之類的佔位字，每次回應才代換，建置時算不出雜湊，
// 所以只在開發伺服器放行 'unsafe-inline'；--check 會拒絕這種輸出。
// ═══════════════════════════════════════════════════
'use strict';

const crypto = require('crypto');
const fs = require('fs');
const path = require('path');

const SERVE_PLACEHOLDER = '{{__TRUNK';

function fail(message) {
  console.error(`[csp-hash] 失敗：${message}`);
  process.exit(1);
}

/** 註解裡的 <script>、CSP 字樣不算數。以等長空白取代，位移才不會跑掉。 */
function blankComments(html) {
  return html.replace(/<!--[\s\S]*?-->/g, (c) => ' '.repeat(c.length));
}

function parseScripts(html) {
  const visible = blankComments(html);
  const scripts = [];
  const re = /<script\b([^>]*)>([\s\S]*?)<\/script\s*>/gi;
  for (let m; (m = re.exec(visible)); ) {
    const bodyStart = m.index + m[0].indexOf('>') + 1;
    // 內容從原文取：script 裡的 <!-- 不是 HTML 註解。
    const body = html.slice(bodyStart, bodyStart + m[2].length);
    const src = /\bsrc\s*=\s*(?:"([^"]*)"|'([^']*)'|([^\s"'>]+))/i.exec(m[1]);
    scripts.push({ src: src ? src[1] ?? src[2] ?? src[3] : null, body });
  }
  const opened = (visible.match(/<script\b/gi) || []).length;
  if (opened !== scripts.length) fail(`有 ${opened} 個 <script>，只解析出 ${scripts.length} 個`);
  return { scripts, visible };
}

/** 瀏覽器解析 HTML 時先把 CRLF 正規化成 LF，雜湊要算在正規化之後的內容上。 */
function hashOf(body) {
  const text = body.replace(/\r\n?/g, '\n');
  return `'sha256-${crypto.createHash('sha256').update(text, 'utf8').digest('base64')}'`;
}

function findCsp(html, visible) {
  const metas = [...visible.matchAll(/<meta\b[^>]*http-equiv\s*=\s*["']Content-Security-Policy["'][^>]*>/gi)];
  if (metas.length !== 1) fail(`應有剛好 1 個 CSP <meta>，實際 ${metas.length} 個`);
  const start = metas[0].index;
  const tag = html.slice(start, start + metas[0][0].length);
  const content = /\bcontent\s*=\s*"([^"]*)"/i.exec(tag);
  if (!content) fail('CSP <meta> 沒有 content="…"');
  const valueStart = start + content.index + content[0].indexOf('"') + 1;
  // CSP 只管得到 <meta> 之後的 script，前面若有就是漏網之魚。
  if (/<script\b/i.test(visible.slice(0, start))) fail('CSP <meta> 之前就有 <script>，不受 CSP 管轄');
  return { value: content[1], start: valueStart, end: valueStart + content[1].length };
}

function scriptSources(policy) {
  const found = policy.split(';').map((d) => d.trim()).filter((d) => /^script-src(\s|$)/i.test(d));
  if (found.length !== 1) fail(`應有剛好 1 個 script-src，實際 ${found.length} 個`);
  return found[0].split(/\s+/).slice(1);
}

/** 回傳所有問題；空陣列代表每段 script 都有涵蓋、且沒有放寬。 */
function problems(html) {
  const { scripts, visible } = parseScripts(html);
  const sources = scriptSources(findCsp(html, visible).value);
  const out = [];
  if (sources.includes("'unsafe-inline'")) out.push("script-src 含 'unsafe-inline'");
  if (sources.includes("'unsafe-eval'")) out.push("script-src 含 'unsafe-eval'");
  if (html.includes(SERVE_PLACEHOLDER)) out.push('這是 trunk serve 的輸出，不可部署');
  for (const s of scripts) {
    if (s.src === null) {
      if (!sources.includes(hashOf(s.body))) out.push(`inline script 未列入 CSP：${s.body.trim().slice(0, 60)}…`);
    } else if (/^([a-z][a-z0-9+.-]*:|\/\/)/i.test(s.src) || !sources.includes("'self'")) {
      out.push(`外部 script 不是同源：${s.src}`);
    }
  }
  // 事件屬性（onclick="…"）與 javascript: 網址都不會被雜湊涵蓋
  const tagsOnly = visible.replace(/(<script\b[^>]*>)[\s\S]*?(<\/script\s*>)/gi, '$1$2');
  const handler = /<[a-z][^>]*\s(on[a-z]+)\s*=/i.exec(tagsOnly);
  if (handler) out.push(`有 inline 事件屬性 ${handler[1]}`);
  if (/(?:href|src)\s*=\s*["']?\s*javascript:/i.test(tagsOnly)) out.push('有 javascript: 網址');
  return out;
}

function rewrite(html) {
  const { scripts, visible } = parseScripts(html);
  const csp = findCsp(html, visible);
  const inline = scripts.filter((s) => s.src === null);
  const serving = inline.some((s) => s.body.includes(SERVE_PLACEHOLDER));
  const hashes = [...new Set(inline.map((s) => hashOf(s.body)))];

  // 先拿掉舊的雜湊，重跑結果才會相同。有任何雜湊時瀏覽器會忽略
  // 'unsafe-inline'，所以 serve 模式不能兩者並列。
  const kept = scriptSources(csp.value).filter((s) => !/^'sha\d+-/.test(s) && s !== "'unsafe-inline'");
  const sources = [...kept, ...(serving ? ["'unsafe-inline'"] : hashes)];
  const policy = csp.value
    .split(';')
    .map((d) => (/^\s*script-src(\s|$)/i.test(d) ? `${/^\s*/.exec(d)[0]}script-src ${sources.join(' ')}` : d))
    .join(';');
  return { html: html.slice(0, csp.start) + policy + html.slice(csp.end), serving, count: hashes.length };
}

function main() {
  const args = process.argv.slice(2);
  const check = args[0] === '--check';
  const given = check ? args[1] : args[0];
  const staging = process.env.TRUNK_STAGING_DIR;
  const file = given || (staging && path.join(staging, 'index.html'));
  if (!file) fail('沒有指定 index.html（也不在 Trunk hook 裡）');
  if (!fs.existsSync(file)) fail(`找不到 ${file}`);

  let html = fs.readFileSync(file, 'utf8');
  if (!check) {
    const result = rewrite(html);
    fs.writeFileSync(file, result.html);
    if (result.serving) {
      console.log("[csp-hash] trunk serve：開發伺服器放行 'unsafe-inline'（不可部署）");
      return;
    }
    html = result.html;
    console.log(`[csp-hash] 已把 ${result.count} 段 inline script 的雜湊寫入 CSP`);
  }
  const found = problems(html);
  if (found.length) fail(found.join('；'));
  if (check) console.log('[csp-hash] 通過：每段 script 都有 CSP 涵蓋');
}

main();

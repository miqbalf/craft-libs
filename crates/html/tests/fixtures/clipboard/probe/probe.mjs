// CP-W0 clipboard probe. Run inside mcr.microsoft.com/playwright:v1.49.1-noble under xvfb-run.
import { chromium, firefox } from 'playwright';
import http from 'node:http';
import fs from 'node:fs';
import path from 'node:path';

const WORK = '/work';
const OUT = '/out';
const PORT = 18091;
const ORIGIN = `http://127.0.0.1:${PORT}`;
const OO_URL = process.env.OO_URL || '';
const GDOCS = (process.env.GDOCS || '').split(',').filter(Boolean);
const ONLY = (process.env.ONLY || '').split(',').filter(Boolean);
const want = (k) => ONLY.length === 0 || ONLY.includes(k);
const results = {};
const log = (...a) => console.log(new Date().toISOString(), ...a);
const OUTFILE = () => path.join(OUT, `results-${process.env.HEADLESS === '1' ? 'chrhl' : 'chr'}-${ONLY.join('_') || 'all'}.json`);
const flush = () => fs.writeFileSync(OUTFILE(), JSON.stringify(results, null, 2));
setInterval(flush, 5000).unref();
setTimeout(() => { results.watchdog = 'killed after 11 min'; flush(); process.exit(2); }, 11 * 60 * 1000).unref();

const server = http.createServer((req, res) => {
  const p = path.join(WORK, decodeURIComponent(req.url.split('?')[0]));
  if (!p.startsWith(WORK) || !fs.existsSync(p) || fs.statSync(p).isDirectory()) { res.writeHead(404); return res.end(); }
  const ext = path.extname(p);
  const ct = { '.html': 'text/html; charset=utf-8', '.png': 'image/png', '.docx': 'application/vnd.openxmlformats-officedocument.wordprocessingml.document', '.rtf': 'application/rtf' }[ext] || 'application/octet-stream';
  res.writeHead(200, { 'content-type': ct, 'access-control-allow-origin': '*' });
  fs.createReadStream(p).pipe(res);
});
await new Promise((r) => server.listen(PORT, '0.0.0.0', r));

const HOOK = `(() => {
  window.__setData = [];
  const orig = DataTransfer.prototype.setData;
  DataTransfer.prototype.setData = function (t, v) {
    try { window.__setData.push({ type: t, len: String(v).length, value: String(v) }); } catch (e) {}
    return orig.call(this, t, v);
  };
  if (navigator.clipboard) {
    const w = navigator.clipboard.write && navigator.clipboard.write.bind(navigator.clipboard);
    if (w) navigator.clipboard.write = async (items) => { window.__setData.push({ asyncWrite: items.map(i => Array.from(i.types)) }); return w(items); };
    const wt = navigator.clipboard.writeText && navigator.clipboard.writeText.bind(navigator.clipboard);
    if (wt) navigator.clipboard.writeText = async (t) => { window.__setData.push({ asyncWriteText: String(t).length }); return wt(t); };
  }
  window.addEventListener('copy', (e) => { try { window.__setData.push({ copyEventTypesAtWindow: Array.from(e.clipboardData.types), defaultPrevented: e.defaultPrevented }); } catch (x) {} });
})();`;

async function pasteInto(page) {
  const n = await page.evaluate(() => window.__pastes.length);
  await page.click('#pa');
  await page.keyboard.press('Control+V');
  for (let i = 0; i < 40; i++) {
    await page.waitForTimeout(150);
    if ((await page.evaluate(() => window.__pastes.length)) > n) break;
  }
  return page.evaluate(() => window.__pastes[window.__pastes.length - 1] || null);
}

function saveRaw(prefix, rec) {
  if (!rec) return;
  for (const [t, v] of Object.entries(rec.data || {})) {
    const safe = t.replace(/[^a-z0-9.+-]+/gi, '_');
    fs.writeFileSync(path.join(OUT, `${prefix}.${safe}.txt`), v);
  }
  (rec.files || []).forEach((f, i) => fs.writeFileSync(path.join(OUT, `${prefix}.file${i}.${(f.type.split('/')[1] || 'bin')}`), Buffer.from(f.b64, 'base64')));
}
const slim = (rec) => rec && ({ ...rec, data: Object.fromEntries(Object.entries(rec.data || {}).map(([k, v]) => [k, { len: v.length, head: v.slice(0, 300) }])), files: (rec.files || []).map(({ b64, ...r }) => r) });

async function capturePage(ctx) {
  const p = await ctx.newPage();
  await p.goto(`${ORIGIN}/capture.html`);
  return p;
}

async function syntheticChromium(browser, tag) {
  const ctx = await browser.newContext();
  await ctx.grantPermissions(['clipboard-read', 'clipboard-write'], { origin: ORIGIN });
  const page = await capturePage(ctx);
  const r = {};
  log('S1'); r.__step='S1'; results[`${tag}-synthetic`] = r; // S1: screenshot-like image/png only, via async write
  await page.click('#btn');
  r.s1_write_png = await page.evaluate(async () => {
    const b = await (await fetch('/screenshot.png')).blob();
    try { await navigator.clipboard.write([new ClipboardItem({ 'image/png': b })]); return 'ok'; } catch (e) { return String(e); }
  });
  let rec = await pasteInto(page); saveRaw(`${tag}-s1-png-paste`, rec);
  r.s1_paste = slim(rec);
  r.s1_read = await page.evaluate(() => window.readAsync());
  log('S2'); r.__step='S2'; results[`${tag}-synthetic`] = r; // S2: html + plain + png in one ClipboardItem
  r.s2_write = await page.evaluate(async () => {
    const png = await (await fetch('/screenshot.png')).blob();
    const html = new Blob(['<p><b>bold</b> <span style="color:#c00000">red</span></p><img src="data:image/png;base64,iVBORw0KGgo=">'], { type: 'text/html' });
    const txt = new Blob(['bold red'], { type: 'text/plain' });
    try { await navigator.clipboard.write([new ClipboardItem({ 'text/html': html, 'text/plain': txt, 'image/png': png })]); return 'ok'; } catch (e) { return String(e); }
  });
  rec = await pasteInto(page); saveRaw(`${tag}-s2-mixed-paste`, rec);
  r.s2_paste = slim(rec);
  r.s2_read = await page.evaluate(() => window.readAsync());
  log('S3'); r.__step='S3'; results[`${tag}-synthetic`] = r; // S3: text/rtf via async write (expected to be refused) and web custom format
  r.s3_rtf_write = await page.evaluate(async () => {
    try { await navigator.clipboard.write([new ClipboardItem({ 'text/rtf': new Blob(['{\\rtf1 x}'], { type: 'text/rtf' }) })]); return 'ok'; } catch (e) { return String(e); }
  });
  r.s3_web_custom_write = await page.evaluate(async () => {
    try {
      await navigator.clipboard.write([new ClipboardItem({ 'text/plain': new Blob(['plain'], { type: 'text/plain' }), 'web application/x-craft-test': new Blob(['{"craft":1}'], { type: 'web application/x-craft-test' }) })]);
      return 'ok';
    } catch (e) { return String(e); }
  });
  rec = await pasteInto(page); r.s3_paste = slim(rec);
  r.s3_read = await page.evaluate(() => window.readAsync());
  r.s3_read_unsanitized_html = await page.evaluate(() => window.readAsync({ unsanitized: ['text/html'] }));
  log('S4'); r.__step='S4'; results[`${tag}-synthetic`] = r; // S4: sync copy event with setData html, plain, rtf, custom
  await page.evaluate(() => {
    window.__copyPayload = { 'text/plain': 'sync plain', 'text/html': '<p><i>sync</i> <u>html</u></p>', 'text/rtf': '{\\rtf1\\ansi {\\b sync rtf}}', 'application/x-craft-test': '{"craft":2}' };
  });
  await page.click('#pa'); await page.keyboard.press('Control+A'); await page.keyboard.press('Control+C');
  await page.waitForTimeout(300);
  r.s4_copy_log = await page.evaluate(() => window.__copies);
  rec = await pasteInto(page); r.s4_paste = slim(rec);
  r.s4_read = await page.evaluate(() => window.readAsync());
  log('S5'); r.__step='S5'; results[`${tag}-synthetic`] = r; // S5: LibreOffice proxy put on the clipboard (html + rtf) through a copy event
  if (fs.existsSync(path.join(WORK, 'lo/sample.html'))) {
    const loHtml = fs.readFileSync(path.join(WORK, 'lo/sample.html'), 'utf8');
    const loRtf = fs.readFileSync(path.join(WORK, 'lo/sample.rtf'), 'utf8');
    await page.evaluate(([h, rt]) => { window.__copyPayload = { 'text/plain': 'lo', 'text/html': h, 'text/rtf': rt }; }, [loHtml, loRtf]);
    await page.click('#pa'); await page.keyboard.press('Control+A'); await page.keyboard.press('Control+C');
    rec = await pasteInto(page); r.s5_lo_paste = slim(rec);
  }
  await page.evaluate(() => { window.__copyPayload = null; });
  log('S6'); r.__step='S6'; results[`${tag}-synthetic`] = r; // S6: read() without permission grant (fresh context)
  const ctx2 = await browser.newContext();
  const p2 = await capturePage(ctx2);
  r.s6_read_no_grant = await p2.evaluate(() => Promise.race([window.readAsync(), new Promise((res) => setTimeout(() => res({ timeout: 'no answer in 4s (prompt pending)' }), 4000))]));
  await ctx2.close();
  results[`${tag}-synthetic`] = r;
  return { ctx, page };
}

async function onlyofficeCopy(browser, tag) {
  log('onlyoffice');
  const ctx = await browser.newContext({ viewport: { width: 1400, height: 900 } });
  await ctx.grantPermissions(['clipboard-read', 'clipboard-write'], { origin: ORIGIN });
  await ctx.addInitScript(HOOK);
  const page = await ctx.newPage();
  await page.goto(OO_URL, { timeout: 120000 });
  // wait for editor iframe with the document canvas
  let ed = null;
  for (let i = 0; i < 120 && !ed; i++) {
    await page.waitForTimeout(1000);
    for (const f of page.frames()) {
      if (await f.$('#id_main_view, #editor_sdk').catch(() => null)) ed = f;
    }
  }
  await page.waitForTimeout(8000);
  await page.screenshot({ path: path.join(OUT, `${tag}-oo-editor.png`) });
  if (!ed) { results[`${tag}-onlyoffice`] = { error: 'editor frame not found' }; return; }
  const box = await (await ed.$('#id_main_view, #editor_sdk')).boundingBox();
  await page.mouse.click(box.x + box.width / 2, box.y + 200);
  await page.waitForTimeout(500);
  await page.keyboard.press('Control+A');
  await page.waitForTimeout(500);
  await page.keyboard.press('Control+C');
  await page.waitForTimeout(1500);
  const setData = [];
  for (const f of page.frames()) {
    const v = await f.evaluate(() => window.__setData || []).catch(() => []);
    for (const s of v) setData.push({ frame: f.url().slice(0, 120), ...s });
  }
  setData.forEach((s, i) => { if (s.value) fs.writeFileSync(path.join(OUT, `${tag}-oo-setData-${i}.${s.type.replace(/[^a-z0-9.+-]+/gi, '_')}.txt`), s.value); });
  const cap = await capturePage(ctx);
  const rec = await pasteInto(cap); saveRaw(`${tag}-oo-paste`, rec);
  results[`${tag}-onlyoffice`] = {
    setData: setData.map(({ value, ...r }) => ({ ...r, head: value ? value.slice(0, 400) : undefined })),
    paste: slim(rec),
    read: await cap.evaluate(() => window.readAsync()),
  };
  return { ctx, cap };
}

async function gdocsCopy(browser, tag, id) {
  log('gdocs', id);
  const ctx = await browser.newContext({ viewport: { width: 1400, height: 900 } });
  await ctx.grantPermissions(['clipboard-read', 'clipboard-write'], { origin: ORIGIN });
  const page = await ctx.newPage();
  try {
    await page.goto(`https://docs.google.com/document/d/${id}/edit`, { timeout: 60000 });
    await page.waitForTimeout(8000);
    await page.screenshot({ path: path.join(OUT, `${tag}-gdocs-${id.slice(0, 6)}.png`) });
    await page.locator('.kix-appview-editor, body').first().click({ position: { x: 300, y: 300 } }).catch(() => {});
    await page.keyboard.press('Control+A');
    await page.keyboard.press('Control+C');
    await page.waitForTimeout(1500);
    const cap = await capturePage(ctx);
    const rec = await pasteInto(cap); saveRaw(`${tag}-gdocs-${id.slice(0, 6)}-paste`, rec);
    results[`${tag}-gdocs-${id.slice(0, 6)}`] = { paste: slim(rec), read: await cap.evaluate(() => window.readAsync()) };
  } catch (e) { results[`${tag}-gdocs-${id.slice(0, 6)}`] = { error: String(e) }; }
  await ctx.close();
}

async function firefoxPaste(tag) {
  log('ffpaste', tag);
  // Paste whatever is currently on the X11 clipboard into a Firefox page.
  const fb = await firefox.launch({ headless: false });
  const ctx = await fb.newContext();
  const page = await capturePage(ctx);
  const rec = await pasteInto(page); saveRaw(`ff-${tag}`, rec);
  results[`firefox-${tag}`] = { paste: slim(rec), version: fb.version() };
  await fb.close();
}

async function firefoxSynthetic() {
  const fb = await firefox.launch({ headless: false });
  const ctx = await fb.newContext();
  const page = await capturePage(ctx);
  const r = { version: fb.version() };
  await page.click('#btn');
  r.write_png = await page.evaluate(async () => {
    const b = await (await fetch('/screenshot.png')).blob();
    try { await navigator.clipboard.write([new ClipboardItem({ 'image/png': b })]); return 'ok'; } catch (e) { return String(e); }
  });
  r.png_paste = slim(await pasteInto(page));
  await page.evaluate(() => { window.__copyPayload = { 'text/plain': 'sync plain', 'text/html': '<p><i>sync</i></p>', 'text/rtf': '{\\rtf1 x}', 'application/x-craft-test': '{"craft":2}' }; });
  await page.click('#pa'); await page.keyboard.press('Control+A'); await page.keyboard.press('Control+C');
  r.copy_log = await page.evaluate(() => window.__copies);
  r.sync_paste = slim(await pasteInto(page));
  await page.click('#btn');
  r.read = await page.evaluate(() => Promise.race([window.readAsync(), new Promise((res) => setTimeout(() => res({ timeout: '4s' }), 4000))]));
  results['firefox-synthetic'] = r;
  await fb.close();
}

const headed = process.env.HEADLESS !== '1';
const tag = headed ? 'chr' : 'chrhl';
const browser = await chromium.launch({ headless: !headed });
results.chromiumVersion = browser.version();
results.mode = headed ? 'headful under Xvfb (X11 clipboard)' : 'headless';
try {
  if (want('synthetic')) {
    const s = await syntheticChromium(browser, tag);
    // leave the S1-style png on the clipboard for Firefox: write png again
    await s.page.click('#btn');
    await s.page.evaluate(async () => { const b = await (await fetch('/screenshot.png')).blob(); await navigator.clipboard.write([new ClipboardItem({ 'image/png': b })]); });
    if (headed && want('firefox')) await firefoxPaste('from-chromium-png');
    await s.ctx.close();
  }
  if (OO_URL && want('onlyoffice')) {
    const o = await onlyofficeCopy(browser, tag);
    if (o && headed && want('firefox')) await firefoxPaste('from-onlyoffice');
    if (o) await o.ctx.close();
  }
  if (want('gdocs')) for (const id of GDOCS) {
    await gdocsCopy(browser, tag, id);
    if (headed && want('firefox')) await firefoxPaste(`from-gdocs-${id.slice(0, 6)}`);
  }
  if (headed && want('firefox')) await firefoxSynthetic().catch((e) => { results['firefox-synthetic'] = { error: String(e) }; });
} catch (e) { results.fatal = String(e && e.stack || e); }
fs.writeFileSync(path.join(OUT, `results-${tag}-${ONLY.join('_') || 'all'}.json`), JSON.stringify(results, null, 2));
log('done');
await browser.close();
server.close();
process.exit(0);

// Exercise the compiled Rust editor rather than a JavaScript replacement.
import assert from 'node:assert/strict';
import http from 'node:http';
import fs from 'node:fs/promises';
import {existsSync} from 'node:fs';
import path from 'node:path';
import {pathToFileURL} from 'node:url';
import os from 'node:os';

if (!process.env.PLAYWRIGHT_BROWSERS_PATH && existsSync('vendor/browser-tests')) {
  process.env.PLAYWRIGHT_BROWSERS_PATH = path.resolve('vendor/browser-tests');
}
const name = process.argv[2] || 'chromium';
assert(['chromium', 'firefox'].includes(name), 'Choose chromium or firefox');
const root = path.resolve(process.argv[3] || 'dist/web');
const playwright = await import(pathToFileURL(path.resolve('dist/browser-test/node_modules/playwright/index.mjs')));
const server = http.createServer(async (req, res) => {
  try {
    const requested = decodeURIComponent(new URL(req.url, 'http://localhost').pathname);
    const file = path.resolve(root, '.' + (requested === '/' ? '/index.html' : requested));
    if (!file.startsWith(root + path.sep)) { res.writeHead(403); res.end(); return; }
    res.setHeader('Content-Type', {'.html': 'text/html', '.js': 'text/javascript', '.wasm': 'application/wasm'}[path.extname(file)] || 'application/octet-stream');
    res.end(await fs.readFile(file));
  } catch { res.writeHead(404); res.end(); }
});
await new Promise(resolve => server.listen(0, '127.0.0.1', resolve));
const browser = await playwright[name].launch({headless: true, ...(name === 'chromium' ? {
  channel: 'chromium', args: ['--use-angle=swiftshader', '--enable-unsafe-swiftshader'],
} : process.env.PLAYWRIGHT_FIREFOX_EXECUTABLE_PATH ? {executablePath: process.env.PLAYWRIGHT_FIREFOX_EXECUTABLE_PATH} : {})});
const page = await browser.newPage({viewport: {width: 1100, height: 760}});
const errors = [];
page.on('pageerror', error => errors.push(error.message));
page.on('console', message => { if (message.type() === 'error') console.error('Browser:', message.text()); });
const session = () => page.evaluate(() => JSON.parse(localStorage.getItem('jotta-rust-session-v1')));
async function saved(predicate) {
  await page.waitForFunction(predicate, null, {timeout: 15000});
  return session();
}
async function open(name, text) {
  const chooser = page.waitForEvent('filechooser');
  await page.keyboard.press('Control+o');
  await (await chooser).setFiles({name, mimeType: 'text/plain', buffer: Buffer.from(text)});
  await page.waitForFunction(name => {
    const state = JSON.parse(localStorage.getItem('jotta-rust-session-v1'));
    return state?.documents[state.active]?.name === name;
  }, name);
}
const fixture = await fs.mkdtemp(path.join(os.tmpdir(), 'jotta-site-'));
const site = path.join(fixture, 'site');
const html = `<!doctype html><html><head><link rel="stylesheet" href="/css/site.css"></head><body>
<h1 class="preview">Initial page</h1><img id="logo" src="images/logo.svg"><a href="pages/next.html">Next</a>
<script src="js/app.js"></script><script>
try { parent.localStorage; document.body.dataset.isolated='no'; } catch { document.body.dataset.isolated='yes'; }
fetch('data.json').then(response=>response.json()).then(data=>document.body.dataset.data=data.message);
</script></body></html>`;
const css = '.preview { color: rgb(12, 34, 56); } body { background-image: url("../images/logo.svg"); }';
const changedCSS = '.preview { color: rgb(200, 20, 30); } body { background-image: url("../images/logo.svg"); }';
const js = 'document.body.dataset.script="initial";';
for (const directory of ['css', 'js', 'images', 'pages']) await fs.mkdir(path.join(site, directory), {recursive:true});
for (const [file, contents] of Object.entries({
  'index.html':html, 'css/site.css':css, 'js/app.js':js,
  'images/logo.svg':'<svg xmlns="http://www.w3.org/2000/svg" width="2" height="2"><rect width="2" height="2" fill="red"/></svg>',
  'data.json':'{"message":"cached data"}',
  'pages/next.html':'<link rel="stylesheet" href="../css/site.css"><h1 class="preview">Next page</h1><a href="../index.html">Back</a>',
})) await fs.writeFile(path.join(site, file), contents);
const frame = () => page.frameLocator('#preview-frame');
const editor = () => page.locator('#editor');
async function assertEventually(check) {
  const deadline = Date.now() + 15000;
  while (Date.now() < deadline) {
    if (await check()) return;
    await page.waitForTimeout(100);
  }
  assert.fail('Live preview did not update within 15 seconds');
}
async function edit(source) {
  await editor().click({position:{x:350,y:220}});
  await page.keyboard.press('Control+a');
  await page.keyboard.insertText(source);
}
try {
  await page.goto(`http://127.0.0.1:${server.address().port}/`);
  await page.waitForFunction(() => window.jottaTextReady);
  const chooseFolder = page.waitForEvent('filechooser');
  await page.keyboard.press('Control+Shift+o');
  await (await chooseFolder).setFiles(site);
  await page.waitForFunction(() => JSON.parse(localStorage.getItem('jotta-rust-appearance-v1'))?.project === 'browser:site');
  await open('index.html', html);
  assert.equal((await session()).documents.at(-1).key, 'site/index.html');
  await page.keyboard.press('Control+Alt+p');
  await frame().getByRole('heading', {name:'Initial page'}).waitFor();
  await frame().locator('body[data-script="initial"][data-data="cached data"][data-isolated="yes"]').waitFor();
  await frame().locator('#logo').evaluate(image => image.decode());
  assert.equal(await frame().locator('#logo').evaluate(image => image.naturalWidth), 2);
  assert.equal(await frame().locator('h1').evaluate(node => getComputedStyle(node).color), 'rgb(12, 34, 56)');
  assert((await frame().locator('body').evaluate(node => getComputedStyle(node).backgroundImage)).includes('data:image/svg+xml'));
  assert.equal(await page.locator('#preview-frame').getAttribute('sandbox'), 'allow-scripts allow-modals');
  assert((await editor().boundingBox()).width < 900, 'preview did not make room beside the editor');
  await edit(html.replace('Initial page', 'Typed live'));
  await frame().getByRole('heading', {name:'Typed live'}).waitFor();
  assert.equal(await fs.readFile(path.join(site, 'index.html'), 'utf8'), html, 'preview saved the HTML');
  await page.keyboard.press('Control+z');
  await frame().getByRole('heading', {name:'Initial page'}).waitFor();
  await open('site.css', css);
  assert.equal((await session()).documents.at(-1).key, 'site/css/site.css');
  await edit(changedCSS);
  await page.waitForFunction(() => JSON.parse(localStorage.getItem('jotta-rust-session-v1'))?.documents.some(doc=>doc.text.includes('200, 20, 30')));
  await assertEventually(async () => await frame().locator('h1').evaluate(node => getComputedStyle(node).color) === 'rgb(200, 20, 30)');
  const cssDownload = page.waitForEvent('download');
  await page.keyboard.press('Control+s');
  assert.equal((await cssDownload).suggestedFilename(), 'site.css');
  await saved(() => JSON.parse(localStorage.getItem('jotta-rust-session-v1'))?.documents.some(doc=>doc.name==='site.css'&&!doc.dirty&&doc.text.includes('200, 20, 30')));
  await open('app.js', js);
  await edit('document.body.dataset.script="changed while typing";');
  await frame().locator('body[data-script="changed while typing"]').waitFor();
  assert.equal(await fs.readFile(path.join(site, 'js/app.js'), 'utf8'), js, 'preview saved JavaScript');
  await page.keyboard.press('Control+z');
  await frame().locator('body[data-script="initial"]').waitFor();
  await page.keyboard.press('Control+w');
  await saved(() => !JSON.parse(localStorage.getItem('jotta-rust-session-v1'))?.documents.some(doc=>doc.name==='app.js'));
  await frame().getByRole('link', {name:'Next',exact:true}).click();
  await frame().getByRole('heading', {name:'Next page'}).waitFor();
  assert.equal(await frame().locator('h1').evaluate(node => getComputedStyle(node).color), 'rgb(200, 20, 30)');
  await frame().getByRole('link', {name:'Back',exact:true}).click();
  await frame().getByRole('heading', {name:'Initial page'}).waitFor();
  await page.getByRole('button', {name:'Close Web Preview'}).click();
  await page.waitForTimeout(300);
  assert.equal(await page.locator('#preview-panel').isVisible(), false);
  await page.reload();
  await page.waitForFunction(() => window.jottaTextReady);
  await page.evaluate(async () => { const module=await import('./preview.js'); await module.restore_project(); await new Promise(resolve=>requestAnimationFrame(()=>requestAnimationFrame(resolve))); });
  await editor().click({position:{x:350,y:43}});
  await page.keyboard.press('Control+Alt+p');
  await frame().getByRole('heading', {name:'Initial page'}).waitFor();
  await frame().locator('#logo').evaluate(image=>image.decode());
  assert.equal(await frame().locator('h1').evaluate(node => getComputedStyle(node).color), 'rgb(200, 20, 30)', 'saved browser assets did not survive reload');
  await page.screenshot({path:`dist/jotta-web-preview-${name}.png`});
  await page.locator('#preview-resize').hover();
  const grip=await page.locator('#preview-resize').boundingBox();
  await page.mouse.move(grip.x+3,grip.y+250); await page.mouse.down(); await page.mouse.move(grip.x-70,grip.y+250); await page.mouse.up();
  assert((await page.locator('#preview-panel').boundingBox()).width > 500, 'preview divider did not resize');
  await editor().click({position:{x:350,y:190}});
  await page.keyboard.press('Control+Alt+Shift+p');
  await page.waitForTimeout(300);
  assert.equal(await page.locator('#preview-panel').isVisible(), false);
  assert.equal(await fs.readFile(path.join(site, 'index.html'), 'utf8'), html);
  assert.equal(await fs.readFile(path.join(site, 'css/site.css'), 'utf8'), css);
  assert.deepEqual(errors, []);
  console.log(`PASS (${name}): actual Rust Web Preview, folder assets, HTML/CSS/JS typing, undo, downloads, JSON fetch, navigation, sandbox isolation, reload persistence, resizing and close`);
} catch (error) {
  console.error('Preview status:', await page.locator('#preview-status').textContent());
  console.error('Session:', await session());
  await page.screenshot({path:`dist/jotta-web-preview-failure-${name}.png`});
  throw error;
} finally {
  await browser.close(); await new Promise(resolve=>server.close(resolve)); await fs.rm(fixture,{recursive:true,force:true});
}

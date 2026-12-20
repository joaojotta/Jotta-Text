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
const fixture = await fs.mkdtemp(path.join(os.tmpdir(), 'jotta-search-'));
const site = path.join(fixture,'search-project');
await fs.mkdir(path.join(site,'nested'),{recursive:true});
const original = '🦀 café café\n';
await fs.writeFile(path.join(site,'nested','result.txt'),original);
await fs.writeFile(path.join(site,'upper.txt'),'CAFÉ\n');
await fs.writeFile(path.join(site,'binary.bin'),Buffer.from('café\0binary'));
const editor=page.locator('#editor');
async function query(value) {
  await editor.click({position:{x:140,y:83}});
  await page.keyboard.press('Control+a');
  await page.keyboard.insertText(value);
  await page.keyboard.press('Enter');
  await page.waitForTimeout(700);
}
try {
  await page.goto(`http://127.0.0.1:${server.address().port}/`);
  await page.waitForFunction(()=>window.jottaTextReady);
  // The actual rail icon must work even before a folder is selected.
  await editor.click({position:{x:18,y:95}});
  const choose=page.waitForEvent('filechooser');
  await editor.click({position:{x:110,y:181}});
  await (await choose).setFiles(site);
  await page.waitForFunction(()=>JSON.parse(localStorage.getItem('jotta-rust-appearance-v1'))?.project==='browser:search-project');
  await query('café');
  await page.screenshot({path:`dist/jotta-project-search-${name}.png`});
  // Open the first match in an unopened nested file and replace only that selection.
  await editor.click({position:{x:145,y:207}});
  await page.waitForFunction(()=>JSON.parse(localStorage.getItem('jotta-rust-session-v1'))?.documents.at(-1)?.key==='search-project/nested/result.txt');
  await page.keyboard.insertText('selected');
  await saved(()=>JSON.parse(localStorage.getItem('jotta-rust-session-v1'))?.documents.at(-1)?.text==='🦀 selected café\n');
  await page.keyboard.press('Control+z');
  await saved(()=>JSON.parse(localStorage.getItem('jotta-rust-session-v1'))?.documents.at(-1)?.text==='🦀 café café\n');
  // Search unsaved text, reopen the same tab, and keep the original device file intact.
  await page.keyboard.press('Control+End');
  await page.keyboard.insertText('unsaved marker');
  await saved(()=>JSON.parse(localStorage.getItem('jotta-rust-session-v1'))?.documents.at(-1)?.text.endsWith('unsaved marker'));
  await page.keyboard.press('Control+Shift+f');
  await query('unsaved marker');
  await editor.click({position:{x:145,y:207}});
  await page.evaluate(()=>new Promise(resolve=>requestAnimationFrame(()=>requestAnimationFrame(resolve))));
  await page.keyboard.insertText('replaced marker');
  await saved(()=>JSON.parse(localStorage.getItem('jotta-rust-session-v1'))?.documents.at(-1)?.text.endsWith('replaced marker'));
  assert.equal((await session()).documents.length,1,'result click duplicated the open tab');
  await page.keyboard.press('Control+z');
  await saved(()=>JSON.parse(localStorage.getItem('jotta-rust-session-v1'))?.documents.at(-1)?.text.endsWith('unsaved marker'));
  await page.keyboard.press('Control+z');
  await saved(()=>JSON.parse(localStorage.getItem('jotta-rust-session-v1'))?.documents.at(-1)?.text==='🦀 café café\n');
  await page.keyboard.press('Control+Shift+f');
  // Invalid regex cannot keep old clickable matches, and a valid new query recovers.
  await editor.click({position:{x:105,y:118}});
  await query('[');
  await editor.click({position:{x:145,y:207}});
  assert.equal((await session()).documents.length,1);
  await query('CAF[É]');
  await editor.click({position:{x:60,y:118}}); // Match case: only upper.txt remains.
  await page.waitForTimeout(700);
  await editor.click({position:{x:145,y:207}});
  await page.waitForFunction(()=>JSON.parse(localStorage.getItem('jotta-rust-session-v1'))?.documents.at(-1)?.name==='upper.txt');
  await page.keyboard.insertText('exact');
  await saved(()=>JSON.parse(localStorage.getItem('jotta-rust-session-v1'))?.documents.at(-1)?.text==='exact\n');
  await page.keyboard.press('Control+z');
  await page.keyboard.press('Escape');
  assert.equal(await fs.readFile(path.join(site,'nested','result.txt'),'utf8'),original);
  assert.equal(await fs.readFile(path.join(site,'upper.txt'),'utf8'),'CAFÉ\n');
  assert.deepEqual(errors,[]);
  console.log(`PASS (${name}): Search Project rail/folder prompt, nested unopened files, Unicode selections, unsaved buffers, tab reuse, regex/case options, invalid patterns, undo and unchanged source files`);
} catch(error) {
  if (!page.isClosed()) {
    console.error('Session:',await session());
    await page.screenshot({path:`dist/jotta-project-search-failure-${name}.png`});
  }
  throw error;
} finally { await browser.close(); await new Promise(resolve=>server.close(resolve)); await fs.rm(fixture,{recursive:true,force:true}); }

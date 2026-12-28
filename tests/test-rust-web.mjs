// Exercise the compiled Rust editor rather than a JavaScript replacement.
import assert from 'node:assert/strict';
import http from 'node:http';
import fs from 'node:fs/promises';
import path from 'node:path';
import {launchBrowser, waitForEditor} from './rust-web-browser.mjs';

const name = process.argv[2] || 'chromium';
const root = path.resolve(process.argv[3] || 'dist/web');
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
const browser = await launchBrowser(name);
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
try {
  await page.goto(`http://127.0.0.1:${server.address().port}/`);
  await waitForEditor(page);
  await page.keyboard.press('Control+n');
  await page.locator('#editor').click({position: {x: 200, y: 120}});
  await page.keyboard.insertText('Olá 🦀');
  await page.keyboard.press('Enter');
  await page.keyboard.insertText('Jotta Text');
  let state = await saved(() => localStorage.getItem('jotta-rust-session-v1')?.includes('Jotta Text'));
  assert.equal(state.documents[state.active].text, 'Olá 🦀\nJotta Text');
  assert.equal(state.documents[state.active].dirty, true);
  const appearance = () => page.evaluate(() => JSON.parse(localStorage.getItem('jotta-rust-appearance-v1')));
  await page.waitForFunction(() => localStorage.getItem('jotta-rust-appearance-v1'));
  const initialAppearance = await appearance();
  const deviceScale = await page.evaluate(() => window.devicePixelRatio);
  for (const [shortcut, expected] of [
    ['Control+=', initialAppearance.code_size + 1],
    ['Control+Shift+=', initialAppearance.code_size + 2],
    ['Control+-', initialAppearance.code_size + 1],
  ]) {
    await page.keyboard.press(shortcut);
    await page.waitForFunction(size => JSON.parse(localStorage.getItem('jotta-rust-appearance-v1'))?.code_size === size, expected);
    assert.equal((await appearance()).ui_size, initialAppearance.ui_size);
    assert.equal(await page.evaluate(() => window.devicePixelRatio), deviceScale, 'shortcut zoomed the browser page');
  }
  await page.mouse.move(600, 200);
  await page.keyboard.down('Control');
  try {
    await page.mouse.wheel(0, -50);
    await page.waitForFunction(size => JSON.parse(localStorage.getItem('jotta-rust-appearance-v1'))?.code_size > size, initialAppearance.code_size + 1);
    const enlarged = (await appearance()).code_size;
    await page.mouse.wheel(0, 50);
    await page.waitForFunction(size => JSON.parse(localStorage.getItem('jotta-rust-appearance-v1'))?.code_size < size, enlarged);
  } finally {
    await page.keyboard.up('Control');
  }
  assert.equal(await page.evaluate(() => window.devicePixelRatio), deviceScale, 'wheel zoomed the browser page');
  assert.equal((await appearance()).ui_size, initialAppearance.ui_size);
  assert.equal((await session()).documents[state.active].text, 'Olá 🦀\nJotta Text', 'zoom shortcuts inserted text');
  const dialogs = [];
  page.on('dialog', dialog => {
    dialogs.push(dialog.type());
    return dialog.accept();
  });
  const zoomedSize = (await appearance()).code_size;
  await page.keyboard.press('Control+End');
  await page.keyboard.insertText(' before reload');
  await page.evaluate(() => new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve))));
  await page.reload();
  await waitForEditor(page);
  assert.deepEqual(dialogs, [], 'Recovered edits should not prompt on reload');
  state = await session();
  assert.equal(state.documents[state.active].text, 'Olá 🦀\nJotta Text before reload');
  assert.equal(state.documents[state.active].dirty, true);
  assert.equal((await appearance()).code_size, zoomedSize, 'code zoom did not survive a reload');
  await page.locator('#editor').click({position: {x: 200, y: 120}});
  await page.keyboard.press('Control+n');
  await page.keyboard.insertText('One edit');
  await saved(() => localStorage.getItem('jotta-rust-session-v1')?.includes('One edit'));
  await page.keyboard.press('Control+z');
  state = await saved(() => {
    const state = JSON.parse(localStorage.getItem('jotta-rust-session-v1'));
    return state?.documents.length === 2 && state.documents[state.active].text === '';
  });
  await page.keyboard.press('Control+Shift+z');
  await saved(() => localStorage.getItem('jotta-rust-session-v1')?.includes('One edit'));

  await open('alpha.txt', 'Alpha\r\n');
  await page.keyboard.press('Control+End');
  await page.keyboard.insertText('Unsaved α');
  await saved(() => localStorage.getItem('jotta-rust-session-v1')?.includes('Unsaved α'));
  await open('beta.txt', 'Beta\n');
  state = await session();
  const order = state.documents.map(doc => doc.name);
  assert.deepEqual(order.slice(-2), ['alpha.txt', 'beta.txt']);
  await open('alpha.txt', 'Replacement from disk');
  state = await session();
  assert.deepEqual(state.documents.map(doc => doc.name), order, 'reopen changed order or duplicated the tab');
  assert(state.documents[state.active].text.includes('Unsaved α'), 'reopen overwrote unsaved changes');
  assert(!state.documents[state.active].text.includes('Replacement from disk'));

  const downloadEvent = page.waitForEvent('download');
  await page.keyboard.press('Control+s');
  const download = await downloadEvent;
  assert.equal(download.suggestedFilename(), 'alpha.txt');
  assert.equal(await fs.readFile(await download.path(), 'utf8'), state.documents[state.active].text);
  await saved(() => {
    const state = JSON.parse(localStorage.getItem('jotta-rust-session-v1'));
    return state && state.documents[state.active].dirty === false;
  });
  await page.reload();
  await waitForEditor(page);
  state = await session();
  assert.deepEqual(state.documents.map(doc => doc.name), order);
  assert.equal(state.documents[state.active].name, 'alpha.txt');
  await page.locator('#editor').click({position: {x: 200, y: 120}});
  await page.keyboard.press('Control+End');
  await page.keyboard.insertText(' after recovery');
  await saved(() => localStorage.getItem('jotta-rust-session-v1')?.includes(' after recovery'));
  await page.keyboard.press('Control+Shift+s');
  await page.getByRole('dialog').getByRole('textbox').fill('cancelled.txt');
  await page.getByRole('dialog').getByRole('button', {name: 'Cancel'}).click();
  await page.keyboard.insertText(' after cancel');
  state = await saved(() => localStorage.getItem('jotta-rust-session-v1')?.includes(' after cancel'));
  assert.equal(state.documents[state.active].name, 'alpha.txt', 'cancelled Save As renamed the tab');
  const contents = state.documents[state.active].text;
  await page.keyboard.press('Control+Shift+s');
  await page.getByRole('dialog').getByRole('textbox').fill('copy.txt');
  const saveAsDownload = page.waitForEvent('download');
  await page.getByRole('dialog').getByRole('button', {name: 'Download'}).click();
  const copy = await saveAsDownload;
  assert.equal(copy.suggestedFilename(), 'copy.txt');
  assert.equal(await fs.readFile(await copy.path(), 'utf8'), contents, 'dialog input leaked into the editor');
  await saved(() => {
    const state = JSON.parse(localStorage.getItem('jotta-rust-session-v1'));
    return state?.documents[state.active].name === 'copy.txt';
  });
  const rawCode = '// café café\nconst value=42';
  await open('format.js', rawCode);
  await page.keyboard.press('Control+Alt+Shift+f');
  state = await saved(() => {
    const state = JSON.parse(localStorage.getItem('jotta-rust-session-v1'));
    return state?.documents[state.active].text === '// café café\nconst value = 42;\n';
  });
  assert.equal(state.documents[state.active].dirty, true, 'formatter saved the source');
  await page.keyboard.press('Control+z');
  await saved(() => JSON.parse(localStorage.getItem('jotta-rust-session-v1'))?.documents.at(-1)?.text === '// café café\nconst value=42');
  await page.keyboard.press('Control+Home');
  await page.keyboard.press('Control+f');
  await page.keyboard.insertText('café');
  await page.waitForTimeout(300);
  await page.screenshot({path: `dist/jotta-find-${name}.png`});
  await page.keyboard.press('Enter');
  await page.keyboard.press('Shift+Enter');
  await page.locator('#editor').click({position: {x: 200, y: 170}});
  await page.keyboard.press('Control+End');
  await page.keyboard.insertText('!');
  await saved(() => JSON.parse(localStorage.getItem('jotta-rust-session-v1'))?.documents.at(-1)?.text === '// café café\nconst value=42!');
  await page.keyboard.press('Control+z');
  await saved(() => JSON.parse(localStorage.getItem('jotta-rust-session-v1'))?.documents.at(-1)?.text === '// café café\nconst value=42');
  await page.keyboard.press('Control+h');
  await page.waitForTimeout(100);
  await page.mouse.click(700, 122);
  await page.keyboard.insertText('tea');
  await page.screenshot({path: `dist/jotta-replace-${name}.png`});
  await page.mouse.click(1045, 122);
  await saved(() => JSON.parse(localStorage.getItem('jotta-rust-session-v1'))?.documents.at(-1)?.text === '// tea tea\nconst value=42');
  await page.keyboard.press('Escape');
  await page.keyboard.press('Control+z');
  await saved(() => JSON.parse(localStorage.getItem('jotta-rust-session-v1'))?.documents.at(-1)?.text === '// café café\nconst value=42');
  // Keep the worker alive long enough to exercise real cancellation and a late
  // result after typing, without depending on the machine's formatting speed.
  await page.evaluate(() => {
    const NativeWorker = window.Worker;
    window.testFormatWorkers = 0;
    window.testFormatStops = 0;
    window.Worker = class extends NativeWorker {
      constructor(...args) { super(...args); window.testFormatWorkers++; }
      postMessage(payload) { this.pendingMessage = setTimeout(() => super.postMessage(payload), 600); }
      terminate() { clearTimeout(this.pendingMessage); window.testFormatStops++; super.terminate(); }
    };
  });
  await page.keyboard.press('Control+Alt+Shift+f');
  await page.waitForFunction(() => window.testFormatWorkers === 1);
  await page.keyboard.press('Control+Alt+Shift+x');
  await page.waitForFunction(() => window.testFormatStops === 1);
  await page.waitForTimeout(1000);
  assert.equal((await session()).documents.at(-1).text, rawCode, 'cancelled formatting changed the buffer');
  await page.keyboard.press('Control+End');
  await page.keyboard.press('Control+Alt+Shift+f');
  await page.waitForFunction(() => window.testFormatWorkers === 2);
  await page.keyboard.insertText(' // newer');
  await saved(() => JSON.parse(localStorage.getItem('jotta-rust-session-v1'))?.documents.at(-1)?.text.endsWith(' // newer'));
  await page.waitForTimeout(1000);
  assert.equal((await session()).documents.at(-1).text, rawCode + ' // newer', 'late formatting overwrote newer edits');
  await page.screenshot({path: `dist/rust-preview-${name}.png`});
  const expectText = text => page.waitForFunction(text => {
    const state = JSON.parse(localStorage.getItem('jotta-rust-session-v1'));
    return state?.documents[state.active]?.text === text;
  }, text, {timeout: 15000});
  await open('completion.js', 'console.');
  await page.keyboard.press('Control+End');
  await page.keyboard.insertText('lo');
  await expectText('console.lo');
  await page.keyboard.press('Tab');
  await expectText('console.log');
  await open('emmet.html', '');
  await page.keyboard.insertText('ul>li.item$*2');
  await expectText('ul>li.item$*2');
  await page.keyboard.press('Tab');
  const list = '<ul>\n  <li class="item1"></li>\n  <li class="item2"></li>\n</ul>';
  await expectText(list);
  await page.keyboard.insertText('🦀');
  await expectText(list.replace('></li>', '>🦀</li>'));
  await page.keyboard.press('Control+End');
  await page.keyboard.press('Control+z');
  await expectText(list);
  await page.keyboard.insertText('first');
  await expectText(list.replace('></li>', '>first</li>'));
  await open('emmet.css', 'm10');
  await page.keyboard.press('Control+End');
  await page.keyboard.press('Tab');
  await expectText('margin: 10px;');
  await open('starter.html', '!');
  await page.keyboard.press('Control+End');
  await page.keyboard.press('Tab');
  await saved(() => JSON.parse(localStorage.getItem('jotta-rust-session-v1'))?.documents.at(-1)?.text.startsWith('<!DOCTYPE html>'));
  await page.keyboard.insertText('pt');
  await page.keyboard.press('Tab');
  await page.keyboard.insertText('Olá');
  await page.keyboard.press('Tab');
  await page.keyboard.insertText('here');
  await saved(() => {
    const text = JSON.parse(localStorage.getItem('jotta-rust-session-v1'))?.documents.at(-1)?.text;
    return text?.includes('<html lang="pt">') && text.includes('<title>Olá</title>') && text.includes('<body>\n  here\n</body>');
  });
  console.log(`PASS (${name}): autocomplete, HTML/CSS Emmet, Unicode caret restoration`);
  assert.deepEqual(errors, []);
  console.log(`PASS (${name}): Rust/WASM editing, editor-only zoom, Unicode, undo/redo, import/export, recovery, formatting/cancel/stale results and themed Find/Replace All`);
} catch (error) {
  console.error('Last session:', await session());
  await page.screenshot({path: `dist/rust-preview-failure-${name}.png`});
  throw error;
} finally {
  await browser.close();
  await new Promise(resolve => server.close(resolve));
}

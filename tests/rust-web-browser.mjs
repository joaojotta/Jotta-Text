import assert from 'node:assert/strict';
import {existsSync} from 'node:fs';
import path from 'node:path';

export async function launchBrowser(name) {
  assert(['chromium', 'firefox'].includes(name), 'Choose chromium or firefox');
  if (!process.env.PLAYWRIGHT_BROWSERS_PATH && existsSync('vendor/browser-tests')) {
    process.env.PLAYWRIGHT_BROWSERS_PATH = path.resolve('vendor/browser-tests');
  }
  const {chromium, firefox} = await import('../dist/browser-test/node_modules/playwright/index.mjs');
  if (name === 'chromium') {
    return chromium.launch({
      headless: true, channel: 'chromium',
      args: ['--use-angle=swiftshader', '--enable-unsafe-swiftshader'],
    });
  }
  return firefox.launch({
    headless: process.env.JOTTA_FIREFOX_HEADED !== '1',
    executablePath: process.env.PLAYWRIGHT_FIREFOX_EXECUTABLE_PATH || undefined,
  });
}

export async function waitForEditor(page) {
  await page.waitForFunction(() => window.jottaTextReady ||
    document.getElementById('loading')?.textContent.startsWith('Could not start Jotta Text'));
  if (!await page.evaluate(() => window.jottaTextReady)) {
    throw new Error(await page.locator('#loading').textContent());
  }
}

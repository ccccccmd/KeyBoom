// Optional end-to-end check. Requires a local Chromium and Playwright, no external site.
const { chromium } = require('playwright');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const { pathToFileURL } = require('node:url');
const http = require('node:http');

async function main() {
  const { build } = await import('./site.mjs');
  const local = build();
  const dir = build('example/KeyBoom', 'https://example.invalid/KeyBoom/');
  const types = {html:'text/html; charset=utf-8', js:'text/javascript', css:'text/css', svg:'image/svg+xml',
    gif:'image/gif', webp:'image/webp', jpg:'image/jpeg', png:'image/png', ico:'image/x-icon'};
  const server = http.createServer((req, res) => {
    const url = new URL(req.url, 'http://localhost');
    let name = url.pathname.slice('/KeyBoom/'.length);
    if (!name || name.endsWith('/')) name += 'index.html';
    const file = path.resolve(dir, name);
    if (!url.pathname.startsWith('/KeyBoom/') || !file.startsWith(dir + path.sep) || !fs.existsSync(file))
      return res.writeHead(404).end();
    res.setHeader('content-type', types[name.split('.').pop()] || 'application/octet-stream');
    res.end(fs.readFileSync(file));
  });
  const browser = await chromium.launch({
    headless: true, executablePath: process.env.KEYBOOM_CHROMIUM || undefined,
    chromiumSandbox: true, args: ['--enable-webgl','--disable-background-networking']
  });
  const errors = [];
  try {
    await new Promise(resolve => server.listen(0, '127.0.0.1', resolve));
    const url = 'http://127.0.0.1:' + server.address().port + '/KeyBoom/';
    const context = await browser.newContext({hasTouch: true});
    await context.route('**/*', route => {
      const src = route.request().url();
      if (/^(file|blob|data):/.test(src) || src.startsWith(url)) return route.continue();
      errors.push(src);
      return route.abort();
    });
    const page = await context.newPage();
    page.setDefaultTimeout(8000);
    page.on('pageerror', e => errors.push(e.message));
    page.on('response', r => { if (r.status() >= 400) errors.push(r.url()); });
    const meter = () => page.locator('.meter').getAttribute('aria-valuenow');
    const visible = selector => page.locator(selector).isVisible();
    const open = async (src, width = 1440, height = 900) => {
      await page.setViewportSize({width, height});
      await page.goto(src);
      await page.waitForFunction(() => document.querySelectorAll('.ticks i').length === 16);
      assert.ok(await page.evaluate(() => document.documentElement.scrollWidth === innerWidth));
      assert.equal(await meter(), '0');
    };
    const burst = async () => {
      await page.keyboard.press('Control+A');
      await page.keyboard.press('ArrowRight');
      assert.equal(await meter(), '0');
      await page.keyboard.press('a');
      assert.equal(await meter(), '1');
      for (const key of ['Space', 'Enter']) await page.keyboard.press(key);
      assert.equal(await meter(), '3');
      // Keep the 32-hit timing independent of cold WebGL startup.
      const canvas = page.locator('#mountain canvas');
      const rendered = canvas.waitFor({state:'visible'});
      for (let i = 4; i <= 32; i++) {
        await page.keyboard.press('b');
        assert.equal(await meter(), String((i-1)%16+1));
        await page.waitForTimeout(42);
      }
      await rendered;
      await page.waitForFunction(() => document.querySelector('.meter').getAttribute('aria-valuenow') === '0');
      assert.ok(await visible('#mountain picture img'));
    };
    await open(pathToFileURL(path.join(local, 'zh-CN/index.html')).href);
    await burst();
    await page.locator('#demo').click();
    assert.equal(await page.locator('#demo').getAttribute('aria-pressed'), 'true');
    await page.keyboard.press('d');
    assert.equal(await meter(), '1');
    assert.equal(await page.locator('#demo').getAttribute('aria-pressed'), 'false');
    await page.locator('.language').click();
    assert.equal(await page.locator('html').getAttribute('lang'), 'en');
    console.log('Local files, default shortcuts, 32 strikes and demo takeover OK');

    await open(url + 'zh-CN/');
    await burst();
    assert.equal(await page.locator('video').count(), 0);
    assert.equal(await page.evaluate(() => performance.getEntriesByType('resource').some(r => r.name.endsWith('.gif'))), false);
    await page.locator('#effects').scrollIntoViewIfNeeded();
    for (const name of ['storm','peak','blade']) {
      await page.locator('[data-theme=' + name + ']').click();
      await page.waitForFunction(name => {
        const image = document.querySelector('#reel');
        return image.src.endsWith('/' + name + '.gif') && image.complete && image.naturalWidth > 0;
      }, name);
      assert.ok((await page.locator('#preview').getAttribute('src')).endsWith('panel-' + name + '.webp'));
      await page.locator('#loop').uncheck();
      assert.ok((await page.locator('#reel').getAttribute('src')).endsWith('poster-' + name + '.png'));
      await page.locator('#loop').check();
    }
    await page.locator('#loop').uncheck();
    await page.evaluate(() => { location.hash = '#guide'; });
    await page.waitForFunction(() => document.querySelector('#reel').src.endsWith('poster-blade.png'));
    await page.waitForFunction(() => document.querySelector('.language').hash === '#guide');
    await page.waitForTimeout(120);
    await page.keyboard.press('d');
    assert.equal(await meter(), '0');
    const other = await page.locator('.language').getAttribute('href');
    await page.goto(other);
    assert.equal(await page.locator('html').getAttribute('lang'), 'en');
    assert.equal(await page.locator('[aria-pressed=true][data-theme]').getAttribute('data-theme'), 'blade');
    assert.equal(new URL(page.url()).hash, '#guide');
    assert.equal(await page.locator('#loop').isChecked(), false);
    assert.match(await page.locator('#how').textContent(), /Twin Blades/);
    console.log('Project path, three GIFs, loop switch, inactive hero, language + theme + anchor OK');

    for (const [src, width, height] of [[url,320,640],[url+'zh-CN/',390,844],[url,1024,768]]) {
      await open(src, width, height);
      for (let i = 1; i <= 16; i++) {
        await page.locator('#mountain').tap();
        assert.equal(await meter(), String(i));
      }
      await page.locator('#try-peak').click();
      const frame = page.frameLocator('#peak-dialog iframe');
      await frame.locator('body.corner #position').waitFor();
      assert.equal(await frame.locator('html').getAttribute('lang'), src === url ? 'en' : 'zh-CN');
      await frame.locator('#paper').click();
      await frame.locator('body.night').waitFor();
      await frame.locator('#position').selectOption('bl');
      await frame.locator('body[data-pos=bl]').waitFor();
      await frame.locator('#strike').click();
      assert.match(await frame.locator('#count').textContent(), /01/);
      const sample = await frame.locator('#labels').getAttribute('data-prose');
      assert.equal(sample.length, 16, 'Each hit reveals one character of the sample.');
      assert.equal(await frame.locator('#prose').textContent(), sample[0]);
      for (let i = 1; i < 16; i++) await page.keyboard.press('k');
      await frame.locator('#prose').filter({hasText: sample}).waitFor({state: 'attached'});
      assert.equal(await frame.locator('#prose').textContent(), sample);
      assert.equal(await meter(), '0');
      await page.keyboard.press('Escape');
      await page.locator('#peak-dialog iframe').waitFor({state:'detached'});
      await page.waitForFunction(() => document.activeElement.id === 'try-peak');
    }
    console.log('Touch 16/16, both desktop simulations, paper, corners and Escape OK');
    for (const [width, height] of [[390,844],[1440,900]]) {
      await open(url+'zh-CN/', width, height);
      await page.locator('.skip').focus();
      await page.keyboard.press('Enter');
      assert.equal(await page.evaluate(() => document.activeElement.id), 'mountain');
      await page.keyboard.press('k');
      assert.equal(await meter(), '1');
      if (width === 390) {
        await page.locator('.menu').click();
        await page.locator('#navigation a[href="#corner"]').click();
        assert.equal(await page.locator('.menu').getAttribute('aria-expanded'), 'false');
      }
      for (const pos of ['br','tl','tr','bl']) {
        await page.locator('[data-corner=' + pos + ']').click();
        assert.equal(await page.locator('.paper').getAttribute('data-pos'), pos);
      }
      for (const opener of ['open-paper', 'paper-preview']) {
        const link = page.locator('#' + opener);
        if (width === 390) await link.tap();
        else await link.click();
        const frame = page.frameLocator('#peak-dialog iframe');
        await frame.locator('body.corner[data-pos=bl]').waitFor();
        await page.keyboard.press('k');
        await frame.locator('#count').filter({ hasText: '01' }).waitFor();
        await page.keyboard.press('Escape');
        await page.waitForFunction(id => document.activeElement.id === id, opener);
      }
    }
    await page.locator('.language').click();
    assert.equal(await page.locator('html').getAttribute('lang'), 'en');
    assert.equal(await page.locator('#paper-preview').getAttribute('data-pos'), 'bl');
    console.log('Skip link, mobile menu, corner selection across languages and return focus OK');
    await page.emulateMedia({reducedMotion:'reduce'});
    await open(url, 1366, 768);
    for (let i = 0; i < 16; i++) await page.keyboard.press('r');
    assert.equal(await meter(), '16');
    assert.ok(await visible('#mountain picture img'));
    assert.equal(await page.evaluate(() => document.getAnimations().length), 0);
    await page.locator('#effects').scrollIntoViewIfNeeded();
    assert.equal(await page.locator('#loop').isChecked(), false);
    assert.ok((await page.locator('#reel').getAttribute('src')).endsWith('poster-storm.png'));
    await page.emulateMedia({reducedMotion:'no-preference'});
    await page.addInitScript(() => { HTMLCanvasElement.prototype.transferControlToOffscreen = undefined; });
    await open(url);
    for (let i = 0; i < 16; i++) await page.keyboard.press('n');
    await page.locator('img.still[data-file=split]:visible').waitFor();
    assert.equal(await meter(), '16');
    console.log('Reduced motion, worker fallback OK');
    assert.deepEqual(errors, []);
  } finally {
    await browser.close();
    server.close();
    for (const folder of [local, dir]) fs.rmSync(folder, {recursive:true,force:true});
  }
}
main().catch(error => { console.error(error); process.exitCode = 1; });

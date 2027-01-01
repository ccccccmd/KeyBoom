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
    gif:'image/gif', mp3:'audio/mpeg', webp:'image/webp', jpg:'image/jpeg', png:'image/png', ico:'image/x-icon'};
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
    chromiumSandbox: true, args: ['--disable-background-networking','--mute-audio']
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
    const still = () => page.waitForFunction(() => {
      const img = document.getElementById('reel');
      return img.src.endsWith('/opening.webp') && img.complete && img.naturalWidth === 960;
    });
    const animated = () => page.waitForFunction(() => {
      const img = document.getElementById('reel');
      return img.src.endsWith('/peak-loop.webp') && img.complete && img.naturalWidth === 768;
    });
    const loop = page.locator('#loop');
    const music = page.locator('#music');
    const rhythm = page.locator('#rhythm');
    const listen = async () => {
      await music.click();
      await page.waitForFunction(() => {
        const track = document.getElementById('rhythm');
        return !track.paused && track.currentTime > 0.05 && !track.error;
      });
      assert.equal(await music.getAttribute('aria-pressed'), 'true');
      assert.ok(await rhythm.evaluate(el => el.loop && el.volume > 0 && !el.muted && Math.abs(el.duration - 8) < 0.05));
    };
    const muted = async () => {
      await page.waitForFunction(() => document.getElementById('rhythm').paused &&
        document.getElementById('music').getAttribute('aria-pressed') === 'false');
    };
    const open = async (src, width = 1440, height = 900) => {
      await page.setViewportSize({width,height});
      await page.goto(src);
      await loop.waitFor({state:'visible'});
      await muted();
      assert.equal(await rhythm.getAttribute('src'), null);
      assert.equal(await page.locator('canvas, iframe, dialog, video, [data-round], [data-corner]').count(), 0);
      assert.equal(await page.locator('.hero #reel').count(), 1);
      assert.deepEqual(await page.locator('.hero .keys kbd').allTextContents(), ['F3','F6','F8','F9']);
      assert.ok(await page.evaluate(() => {
        const keys = Array.from(document.querySelectorAll('.keys li'), item => item.getBoundingClientRect());
        return keys.every((key, i) => key.bottom <= innerHeight && (!i || keys[i-1].right <= key.left + 1));
      }), 'The app shortcut row must fit the first screen at ' + width);
      assert.equal(await page.locator('.keys li span:visible').count(), 4);
      assert.ok(await page.evaluate(() => document.documentElement.scrollWidth === innerWidth));
      for (const selector of ['#reel','#gif-link','#loop','#music','.guide-link']) {
        const rect = await page.locator(selector).boundingBox();
        assert.ok(rect && rect.x >= 0 && rect.x + rect.width <= width + 1, selector + ' width at ' + width);
        assert.ok(rect.y >= 0 && rect.y + rect.height <= height + 1, selector + ' height at ' + height);
      }
      assert.ok((await page.locator('#gif-link').getAttribute('href')).endsWith('assets/peak.gif'));
    };

    for (const src of [pathToFileURL(path.join(local, 'zh-CN/index.html')).href,url+'zh-CN/']) {
      await open(src);
      await animated();
      await page.keyboard.press('a');
      assert.ok(await loop.isChecked());
      const requested = await page.evaluate(() => performance.getEntriesByType('resource').map(entry => entry.name));
      assert.ok(!requested.some(name => /\.gif$|\/peak\/|hero\.js|renderer\.js/.test(name)));
      assert.ok(!requested.some(name => name.endsWith('.mp3')));
      await listen();
      await music.click();
      await muted();
      await listen();
      await loop.focus();
      await page.keyboard.press('Space');
      await still();
      await muted();
      assert.ok(await music.isDisabled());
      await page.locator('.language').click();
      await still();
      assert.equal(await page.locator('html').getAttribute('lang'), 'en');
      assert.ok((await page.locator('#preview').getAttribute('src')).endsWith('panel-peak-en.webp'));
      assert.equal(await loop.isChecked(), false);
      await loop.check();
      await animated();
      await listen();
      await page.locator('.guide-link').click();
      await still();
      await muted();
      await page.waitForFunction(() => document.querySelector('.language').hash === '#guide');
      await page.goto(await page.locator('.language').evaluate(link => link.href));
      assert.equal(new URL(page.url()).hash, '#guide');
      assert.equal(await page.locator('html').getAttribute('lang'), 'zh-CN');
      assert.ok((await page.locator('#preview').getAttribute('src')).endsWith('panel-peak.webp'));
      await page.locator('footer a[href="#top"]').click();
      await animated();
    }
    console.log('Local files and Pages, audio opt-in, mute, 8s track, keyboard, language, anchor and offscreen pause OK');
    for (const [width,height] of [[320,640],[390,844],[768,1024],[820,1180],[1024,768],[1366,768],[1920,1080]]) {
      for (const src of [url,url+'zh-CN/']) {
        await open(src,width,height);
        await animated();
        if (width === 390) {
          await music.tap();
          await page.waitForFunction(() => document.querySelector('#rhythm').currentTime > 0);
        }
        await loop.tap();
        await still();
        await muted();
        await loop.tap();
        await animated();
      }
    }
    console.log('English and Chinese, responsive layout and touch OK');
    await page.emulateMedia({reducedMotion:'reduce'});
    await open(url);
    await still();
    assert.ok(!await loop.isChecked());
    assert.equal(await page.evaluate(() => performance.getEntriesByType('resource').some(r => /(?:\.gif|-loop\.webp)$/.test(r.name))), false);
    await page.emulateMedia({reducedMotion:'no-preference'});
    await animated();
    const staticPage = await browser.newPage({javaScriptEnabled:false});
    await staticPage.goto(url+'zh-CN/');
    assert.ok(await staticPage.locator('#reel').isVisible());
    assert.ok(await staticPage.locator('#gif-link').isVisible());
    assert.ok(!await staticPage.locator('#loop').isVisible());
    assert.ok(!await staticPage.locator('#music').isVisible());
    await staticPage.close();
    console.log('Reduced motion and no-JavaScript still/GIF link OK');
    assert.deepEqual(errors, []);
  } finally {
    await browser.close();
    server.close();
    for (const folder of [local, dir]) fs.rmSync(folder, {recursive:true,force:true});
  }
}
main().catch(error => { console.error(error); process.exitCode = 1; });

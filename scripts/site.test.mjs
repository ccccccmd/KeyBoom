import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync, readdirSync, rmSync } from 'node:fs';
import { join, posix } from 'node:path';
import { runInNewContext, Script } from 'node:vm';
import { build } from './site.mjs';

const script = readFileSync(new URL('../site/assets/site.js', import.meta.url), 'utf8');
const text = (dir, name) => readFileSync(join(dir, name), 'utf8');
function site(t, ...args) {
  const dir = build(...args);
  t.after(() => rmSync(dir, { recursive: true, force: true }));
  return dir;
}

test('both pages are localized, portable and paired under a Pages project subpath', t => {
  const local = site(t);
  const base = 'https://example.invalid/KeyBoom/';
  const out = site(t, 'example/KeyBoom', base.slice(0, -1));
  for (const [path, lang, trial, other] of [
    ['', 'en', 'en.html', 'zh-CN/index.html'],
    ['zh-CN/', 'zh-CN', 'index.html', '../index.html']
  ]) {
    const home = path + 'index.html';
    const page = text(out, home);
    const desktop = text(out, 'assets/peak/' + trial);
    for (const html of [page, desktop]) {
      assert.ok(html.includes('<html lang="' + lang + '">'));
      assert.doesNotMatch(html, /\{\{|\bundefined\b|(?:src|href)="\/|\bdownload\b|\.zip\b/);
      if (lang === 'en') assert.doesNotMatch(html.replace('简体中文', ''), /\p{Script=Han}/u);
      else assert.match(html, /裂峰/);
    }
    assert.ok(text(local, home).includes('href="' + other + '"'));
    assert.ok(page.includes('href="' + other.replace('index.html', '') + '"'));
    assert.ok(page.includes('assets/peak/' + trial + '#corner'));
    assert.match(page, /id="paper-preview"[^>]+aria-controls="peak-dialog"/);
    assert.equal(page.match(/data-corner="(?:tl|tr|bl|br)"/g).length, 4);
    assert.ok(page.includes('rel="canonical" href="' + base + path + '"'));
    assert.ok(page.includes('property="og:url" content="' + base + path + '"'));
    assert.ok(page.includes('content="' + base + 'assets/share.png"'));
    assert.ok(page.includes('https://github.com/example/KeyBoom"'));
    for (const [tag, route] of [['en',''], ['zh-CN','zh-CN/'], ['x-default','']])
      assert.ok(page.includes('hreflang="' + tag + '" href="' + base + route + '"'));
    assert.ok(text(out, 'sitemap.xml').includes('<loc>' + base + path + '</loc>'));
    assert.doesNotMatch(text(local, home), /https:\/\/|rel="canonical"/);
    assert.equal(page.match(/data-theme="/g).length, 3);
    assert.match(page, /id="mountain"/);
    assert.match(page, /aria-valuemax="16"/);
    assert.doesNotMatch(page, /<(?:iframe|video)\b|\.mp4\b/i);
    assert.match(page, /<img id="reel"/);
  }
  assert.equal(text(out, 'sitemap.xml').match(/<loc>/g).length, 2);
  assert.throws(() => build('bad"repo/name'), /repository/);
  assert.throws(() => build('owner/..'), /repository/);
  for (const bad of ['http://test.invalid', 'https://a:b@c.test', 'https://a.test/#frag', 'https://a.test/?x=2'])
    assert.throws(() => build(undefined, bad), /Pages URL/);
});

test('only the shipped assets and localized pages are included, with loadable scripts', t => {
  const out = site(t);
  for (const file of readdirSync(out, {recursive:true, withFileTypes:true})) {
    assert.ok(!file.name.startsWith('.'));
    if (file.isFile()) assert.match(file.name, /^(index\.html|en\.html|.+\.(js|css|jpg|webp|svg|png|ico|gif))$/);
    assert.doesNotMatch(file.name, /^(blade|storm|peak)(-mobile)?\.jpg$/);
  }
  for (const theme of ['storm', 'blade', 'peak']) {
    const gif = readFileSync(join(out, 'assets', theme + '.gif'));
    assert.equal(gif.toString('ascii', 0, 6), 'GIF89a');
    assert.ok(gif.includes('NETSCAPE2.0'), 'The GIF must loop');
    assert.equal(gif.at(-1), 0x3b);
    for (const asset of [theme + '.gif', theme + '-thumb.jpg', 'poster-' + theme + '.png',
      'panel-' + theme + '.webp', 'panel-' + theme + '-mobile.webp']) {
      assert.ok(readFileSync(join(out, 'assets', asset)).length > 2000);
    }
  }
  for (const path of ['index.html','zh-CN/index.html','assets/peak/index.html','assets/peak/en.html']) {
    const scripts = [];
    for (const [, ref] of text(out, path).matchAll(/<script (?:defer )?src="([^"]+)"/g)) {
      const name = posix.join(posix.dirname(path), ref);
      assert.ok(name.startsWith('assets/'));
      scripts.push(text(out, name));
    }
    assert.ok(scripts.length > 0);
    new Script(scripts.join('\n'));
  }
  new Script(runInNewContext(text(out, 'assets/renderer.js') + '\npeakWorkerSource'));
});

function browser(document, window, href) {
  const location = new URL(href);
  const language = { href: new URL('./zh-CN/index.html', location).href };
  document.currentScript = {src: new URL('assets/site.js', location).href};
  document.querySelector = selector => selector === '.language' ? language : null;
  document.dispatchEvent = () => {};
  const history = {replaceState(_, unused, url) { location.href = url; }};
  const motion = {matches: false, addEventListener(type, handler) { this[type] = handler; }};
  window.matchMedia = () => motion;
  let observe;
  class IntersectionObserver {
    constructor(callback) { observe = isIntersecting => callback([{isIntersecting}]); }
    observe(target) { assert.equal(target, document.getElementById('reel')); }
  }
  runInNewContext(script, {URL, Event, document, window, location, history, IntersectionObserver});
  return {language, motion, observe};
}

test('trial starts on demand, ignores unrelated messages and releases focus on exit', () => {
  for (const protocol of ['https:', 'file:']) {
    const events = () => ({ addEventListener(event, handler) { this[event] = handler; } });
    const entry = { ...events(), href: 'assets/peak/index.html', focus() { this.focused = true; } };
    const exit = events();
    const dialog = {
      ...events(), getAttribute: () => "Rift Peak", open: false, querySelector: () => exit,
      appendChild(frame) { this.child = frame; },
      showModal() { this.open = true; },
      close() { this.open = false; this.onClose(); },
      addEventListener(event, handler) { assert.equal(event, 'close'); this.onClose = handler; }
    };
    const nodes = { 'try-peak': entry, 'peak-dialog': dialog, reel: events(), loop: events(), unavailable: {hidden:true}, retry: events() };
    const window = events();
    let created = 0;
    const document = {
      ...events(), getElementById: id => nodes[id], querySelectorAll: () => [],
      createElement(tag) {
        assert.equal(tag, 'iframe');
        created++;
        return {
          ...events(), contentWindow: {}, setAttribute(k, v) { this[k] = v; },
          focus() { this.focused = true; }, remove() { delete dialog.child; }
        };
      }
    };
    browser(document, window, protocol === 'https:' ? 'https://example.invalid/KeyBoom/' : 'file:///site/index.html');
    entry.click({ ctrlKey: true });
    assert.equal(created, 0);
    entry.click({ preventDefault() {} });
    const frame = dialog.child;
    assert.equal(frame.src, entry.href);
    assert.equal(frame.sandbox, protocol === 'file:' ? undefined : 'allow-scripts');
    frame.load();
    assert.ok(frame.focused);
    window.message({ source: {}, data: 'peak:exit' });
    assert.ok(dialog.open);
    window.message({ source: frame.contentWindow, data: 'peak:exit' });
    assert.ok(!dialog.open && !dialog.child && entry.focused);
    entry.click({ preventDefault() {} });
    assert.equal(created, 2);
    exit.click();
    assert.ok(!dialog.open && !dialog.child);
  }
});

test('each strike lands immediately, even while a single release is in progress', () => {
  const source = readFileSync(new URL('../site/assets/peak/stone.js', import.meta.url), 'utf8');
  const { dynamics, charge, beats, NEEDED, RELEASE_DELAY, LOOP } = runInNewContext(
    source + '\n({ dynamics, charge, beats, NEEDED, RELEASE_DELAY, LOOP })'
  );
  assert.equal(NEEDED, 16);
  assert.equal(beats.length, NEEDED);
  assert.equal(charge(dynamics(0)), 0);
  for (const [i, t] of beats.entries()) {
    const state = dynamics(t);
    assert.equal(charge(state), i + 1);
    assert.equal(state.hits.at(-1).age, 0);
    assert.equal(state.opening, 0);
  }
  const time = beats.at(-1) + RELEASE_DELAY + 0.2;
  const release = dynamics(time);
  const extra = dynamics(time, [...beats, time], false);
  assert.ok(release.opening > 0.9);
  assert.equal(extra.hits.at(-1).age, 0);
  assert.equal(extra.opening, release.opening);
  assert.equal(charge(dynamics(LOOP)), 0);
  assert.equal(charge(dynamics(5, [0, 0.1], false)), 0);
});

test('the eclipse, recoil and next charge follow separate clocks', () => {
  const source = readFileSync(new URL('../site/assets/peak/stone.js', import.meta.url), 'utf8');
  const { dynamics, rhythm, strikePeak, SHOT, RELEASE_DELAY } = runInNewContext(
    source + '\n({ dynamics, rhythm, strikePeak, SHOT, RELEASE_DELAY })'
  );
  assert.equal(RELEASE_DELAY, 4 / 60);
  assert.ok(Math.abs(SHOT - 47 / 60) < 1e-9);
  const score = rhythm();
  const events = [];
  for (let i = 1; i <= 52; i++) {
    const t = i * 0.087;
    events.push(t);
    strikePeak(score, t);
    const state = dynamics(t, score);
    assert.equal(state.n, i % 16 || 16);
    assert.equal(state.hits.at(-1).age, 0);
    assert.equal(state.hits.at(-1).id, i % 16 || 16);
    assert.equal(state.q, dynamics(t, events).q);
    if (i % 16 === 0) {
      assert.equal(state.full, t);
      assert.equal(state.q, 1);
      assert.ok(dynamics(t + 0.16, score).opening > 0.94);
      assert.ok(dynamics(t + 0.449, score).opening < 0.1);
    }
  }
  const last = events.at(-1);
  assert.equal(dynamics(last + 1, score).n, 4);
  assert.equal(dynamics(last + 1, score).q, 4 / 16);
  strikePeak(score, last + 3.25);
  assert.equal(score.count, 3);
  assert.equal(dynamics(last + 8, score).n, 0);
  assert.ok(dynamics(0.18, [0, 0.09, 0.18]).speed > dynamics(0.96, [0, 0.48, 0.96]).speed);
  const rapid = rhythm();
  for (let i = 0; i < 1024; i++) strikePeak(rapid, 1);
  assert.equal(rapid.contacts.length, 32);
  assert.equal(dynamics(1, rapid).full, 1);
  assert.equal(dynamics(1 + SHOT - 0.001, rapid).q, 1);
  assert.equal(dynamics(1 + SHOT, rapid).full, 1 + SHOT);
  assert.equal(dynamics(1 + SHOT * 2 + 0.01, rapid).q, 0);
});

test('only the selected GIF loops in view, with localized copy and a still mode', () => {
  const button = theme => ({
    dataset: {theme, caption: theme + ' copy', animation: theme + ' effect', how: theme + ' guide', panel: theme + ' panel'},
    addEventListener(event, callback) { this[event] = callback; },
    setAttribute(key, value) { this[key] = value; }
  });
  const items = ['peak','blade','storm'].map(button);
  const nodes = {
    preview: {}, loop: button(), 'reel-description': {}, reel: button(), how: {}, unavailable: {hidden:true}, retry: button()
  };
  const document = {
    getElementById: id => nodes[id], querySelectorAll: key => key.includes('theme') ? items : [],
    addEventListener(event, callback) { this[event] = callback; }
  };
  const root = 'https://example.invalid/KeyBoom/';
  const {language, motion, observe} = browser(document, button(), root + '?effect=storm#effects');
  assert.equal(nodes.reel.src, root + 'assets/poster-storm.png');
  observe(true);
  assert.equal(nodes.reel.src, root + 'assets/storm.gif');
  items[1].click();
  assert.deepEqual(items.map(item => item['aria-pressed']), ['false','true','false']);
  assert.equal(nodes.preview.src, root + 'assets/panel-blade.webp');
  assert.equal(nodes.preview.alt, 'blade panel');
  assert.equal(nodes.reel.src, root + 'assets/blade.gif');
  assert.equal(nodes.reel.alt, 'blade effect');
  assert.equal(nodes.how.textContent, 'blade guide');
  nodes.reel.error();
  assert.equal(nodes.reel.src, root + 'assets/poster-blade.png');
  assert.equal(nodes.unavailable.hidden, false);
  nodes.retry.click();
  assert.equal(nodes.reel.src, root + 'assets/blade.gif');
  assert.equal(nodes.unavailable.hidden, true);
  nodes.loop.checked = false;
  nodes.loop.change();
  assert.equal(nodes.reel.src, root + 'assets/poster-blade.png');
  assert.equal(nodes['reel-description'].textContent, 'blade copy');
  assert.equal(language.href, root + 'zh-CN/index.html?effect=blade&loop=0#effects');
  items[0].click();
  assert.equal(language.href, root + 'zh-CN/index.html?effect=peak&loop=0#effects');
  assert.equal(nodes.reel.src, root + 'assets/poster-peak.png');
  nodes.loop.checked = true;
  nodes.loop.change();
  assert.equal(nodes.reel.src, root + 'assets/peak.gif');
  document.hidden = true;
  document.visibilitychange();
  assert.equal(nodes.reel.src, root + 'assets/poster-peak.png');
  document.hidden = false;
  document.visibilitychange();
  assert.equal(nodes.reel.src, root + 'assets/peak.gif');
  motion.matches = true;
  motion.change();
  assert.equal(nodes.loop.checked, false);
  assert.equal(nodes.reel.src, root + 'assets/poster-peak.png');
  motion.matches = false;
  motion.change();
  assert.equal(nodes.reel.src, root + 'assets/peak.gif');
  observe(false);
  assert.equal(nodes.reel.src, root + 'assets/poster-peak.png');
});

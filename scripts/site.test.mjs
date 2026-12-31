import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync, readdirSync } from 'node:fs';
import { join } from 'node:path';
import { runInNewContext } from 'node:vm';
import { build, prepare } from './site.mjs';

const html = readFileSync(new URL('../site/index.html', import.meta.url), 'utf8');

test('local preview and project Pages use portable links', () => {
  assert.equal(prepare(html), html);
  const page = prepare(html, 'owner/KeyBoom', 'https://owner.github.io/KeyBoom');
  assert.equal(page.match(/https:\/\/github\.com\/owner\/KeyBoom"/g)?.length, 2);
  assert.match(page, /https:\/\/owner\.github\.io\/KeyBoom\/assets\/share.png/);
  assert.doesNotMatch(page, /\b(?:src|href)="\/|\bdownload\b|\.zip\b/);
  assert.throws(() => prepare(html + '<a href="#missing">'));
  assert.throws(() => prepare(html, 'bad"repo/name'));
});

test('public tree contains only the page and web resources', () => {
  const out = build();
  const tree = readdirSync(out, {recursive: true, withFileTypes: true});
  for (const file of tree) {
    assert.ok(!file.name.startsWith('.'));
    if (file.isFile()) assert.match(file.name, /^(index\.html|.+\.(js|css|jpg|webp|svg|png|ico|mp4))$/);
  }
  for (const theme of ['storm', 'blade']) {
    for (const asset of [theme + '.mp4', theme + '.jpg', 'poster-' + theme + '.png', 'panel-' + theme + '.webp']) {
      assert.ok(readFileSync(join(out, 'assets', asset)).length > 0);
    }
  }
});

test('selecting a theme updates both selectors, preview and silent clip', () => {
  const button = theme => ({
    dataset: {theme},
    addEventListener(event, callback) { this[event] = callback; },
    setAttribute(key, value) { this[key] = value; }
  });
  const items = ['storm','blade','storm','blade'].map(button);
  let pauses = 0;
  const nodes = {
    landscape: {}, compact: {}, preview: {}, 'video-file': {},
    reel: { ...button(), pause() { pauses++; }, load() {} }
  };
  const document = {
    getElementById: id => nodes[id], querySelectorAll: () => items,
    addEventListener(event, callback) { this[event] = callback; }
  };
  const script = readFileSync(new URL('../site/assets/site.js', import.meta.url), 'utf8');
  runInNewContext(script, { document });
  items[1].click();
  assert.deepEqual(items.map(item => item['aria-pressed']), ['false','true','false','true']);
  assert.equal(nodes.landscape.src, 'assets/blade.jpg');
  assert.equal(nodes.compact.srcset, 'assets/blade-mobile.jpg');
  assert.equal(nodes.preview.src, 'assets/panel-blade.webp');
  assert.equal(nodes.reel.poster, 'assets/poster-blade.png');
  assert.equal(nodes.reel.src, 'assets/blade.mp4');
  assert.equal(nodes['video-file'].href, nodes.reel.src);
  items[2].click();
  assert.equal(nodes.reel.src, 'assets/storm.mp4');
  document.hidden = true;
  document.visibilitychange();
  assert.equal(pauses, 3);
});

import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync, readdirSync, rmSync } from 'node:fs';
import { join } from 'node:path';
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
  for (const [path, lang, other] of [
    ['', 'en', 'zh-CN/index.html'],
    ['zh-CN/', 'zh-CN', '../index.html']
  ]) {
    const home = path + 'index.html';
    const page = text(out, home);
    assert.equal(page.match(/<html\b[^>]*\blang="([^"]+)"/)?.[1], lang);
    assert.doesNotMatch(page, /\{\{|\bundefined\b|(?:src|href)="\/|\bdownload\b|\.zip\b/);
    if (lang === 'en') assert.doesNotMatch(page.replace('简体中文', ''), /\p{Script=Han}/u);
    else assert.match(page, /裂峰/);
    assert.ok(text(local, home).includes('href="' + other + '"'));
    assert.ok(page.includes('href="' + other.replace('index.html', '') + '"'));
    assert.doesNotMatch(page, /#(?:corner|effects|mountain)|data-(?:round|corner)|<canvas|<dialog|peak-dialog|hero\.js|renderer\.js|四段连击|文稿|Try a corner|sample document/);
    const hero = page.match(/<section class="hero(?: [^"]+)?"[^>]*>([\s\S]*?)<\/section>/)?.[1];
    assert.ok(hero, 'The home page needs a hero');
    assert.match(hero, /id="reel"[\s\S]*peak-loop\.webp[\s\S]*peak\.gif/);
    assert.deepEqual([...hero.matchAll(/<kbd>(F\d+)<\/kbd>/g)].map(m => m[1]), ['F3','F6','F8','F9']);
    assert.ok(page.includes('rel="canonical" href="' + base + path + '"'));
    assert.ok(page.includes('property="og:url" content="' + base + path + '"'));
    assert.ok(page.includes('content="' + base + 'assets/share.png"'));
    assert.ok(page.includes('https://github.com/example/KeyBoom"'));
    for (const [tag, route] of [['en',''], ['zh-CN','zh-CN/'], ['x-default','']])
      assert.ok(page.includes('hreflang="' + tag + '" href="' + base + route + '"'));
    assert.ok(text(out, 'sitemap.xml').includes('<loc>' + base + path + '</loc>'));
    assert.doesNotMatch(text(local, home), /https:\/\/|rel="canonical"/);
    assert.doesNotMatch(page, /data-theme|storm|blade|雷霆熔金|次元剑气/i);
    assert.equal(page.match(/id="reel"/g).length, 1);
    const panel = lang === 'en' ? 'panel-peak-en' : 'panel-peak';
    assert.ok(page.includes('assets/' + panel + '.webp'));
    assert.ok(page.includes('assets/' + panel + '-mobile.webp'));
    assert.match(page, /id="loop"[^>]*aria-controls="reel"/);
    assert.doesNotMatch(page, /<(?:iframe|video)\b|\.mp4\b/i);
    assert.match(page, /<img id="reel"/);
    assert.match(hero, /<button id="music"[^>]+aria-pressed="false"/);
    assert.match(hero, /<audio id="rhythm" data-src="[^"]+peak-loop\.mp3" preload="none" loop>/);
    assert.doesNotMatch(hero, /\bautoplay\b/);
  }
  assert.equal(text(out, 'sitemap.xml').match(/<loc>/g).length, 2);
  assert.throws(() => build('bad"repo/name'), /repository/);
  assert.throws(() => build('owner/..'), /repository/);
  for (const bad of ['http://test.invalid', 'https://a:b@c.test', 'https://a.test/#frag', 'https://a.test/?x=2'])
    assert.throws(() => build(undefined, bad), /Pages URL/);
});

test('publish a single loop with its matching GIF, without the interactive renderer', t => {
  const out = site(t);
  const assets = readdirSync(join(out,'assets'));
  assert.deepEqual(assets.filter(file => file.endsWith('.js')), ['site.js']);
  assert.deepEqual(assets.filter(file => file.endsWith('.gif')), ['peak.gif']);
  assert.deepEqual(assets.filter(file => file.endsWith('-loop.webp')), ['peak-loop.webp']);
  assert.ok(assets.includes('opening.webp'));
  assert.deepEqual(assets.filter(name => name.endsWith('.mp3')), ['peak-loop.mp3']);
  const audio = readFileSync(join(out, 'assets/peak-loop.mp3'));
  assert.ok(audio.length > 100000 && audio.length < 200000);
  assert.ok(!assets.includes('peak'));
  assert.doesNotMatch(assets.join(' '), /blade|storm|corner|poses|peak-(32|48|64)|summit/);
  assert.doesNotMatch(script, /keydown|keyup|new Worker|requestAnimationFrame/);
  new Script(script);
  const gif = readFileSync(join(out, 'assets/peak.gif'));
  assert.equal(gif.toString('ascii', 0, 6), 'GIF89a');
  assert.ok(gif.includes('NETSCAPE2.0'));
  assert.equal(gif.at(-1), 0x3b);
  assert.deepEqual([gif.readUInt16LE(6), gif.readUInt16LE(8)], [640, 480]);
  const animation = readFileSync(join(out, 'assets/peak-loop.webp'));
  assert.ok(animation.includes('ANIM') && animation.includes('ANMF'));
  assert.deepEqual([animation.readUIntLE(24, 3)+1, animation.readUIntLE(27, 3)+1], [768, 576]);
  assert.ok(animation.length < gif.length);
});

function player({ reduced = false, saveData = false } = {}) {
  const root = 'https://example.invalid/KeyBoom/';
  const location = new URL(root);
  const events = () => ({addEventListener(type, handler) { this[type] = handler; }});
  const reel = {...events(), complete:true, naturalWidth:768, src:root + 'assets/opening.webp', dataset:{animation:'assets/peak-loop.webp'}};
  const language = {href:root + 'zh-CN/'};
  const loop = {...events(), closest:() => ({})};
  const music = {...events(), dataset:{title:'Rhythm',idle:'Enable loop'},
    getAttribute(name) { return this[name]; }, setAttribute(name,value) { this[name] = value; }};
  const rhythm = {...events(), dataset:{src:'assets/peak-loop.mp3'}, paused:true,
    pause() { this.paused = true; }, async play() { this.paused = false; }};
  const nodes = {reel,loop,music,rhythm,'music-error':{hidden:true},unavailable:{hidden:true},retry:events()};
  const document = {...events(), baseURI:root, getElementById:id=>nodes[id], querySelector:()=>language};
  const motion = {...events(), matches:reduced};
  const history = {replaceState(_, unused, url) {location.href = url.href;}};
  let observe;
  class IntersectionObserver {
    constructor(cb) { observe = isIntersecting => cb([{isIntersecting}]); }
    observe(target) { assert.equal(target, reel); }
  }
  runInNewContext(script, {location, document, history, performance, setTimeout, clearTimeout, window:events(), URL, IntersectionObserver,
    matchMedia:()=>motion, navigator:{connection:{saveData}}});
  return { ...nodes, document, observe, motion, language, location };
}

test('the loop stops offscreen, respects preferences and carries playback across languages', () => {
  for (const options of [{reduced:true}, {saveData:true}]) {
    const preview = player(options);
    preview.observe(true);
    assert.equal(preview.loop.checked, false);
    assert.ok(preview.reel.src.endsWith('opening.webp'));
  }
  const {reel, document, observe, motion, loop, language, location} = player();
  const playing = () => reel.src.endsWith('peak-loop.webp');
  assert.ok(!playing());
  observe(true);
  assert.ok(playing());
  document.hidden = true;
  document.visibilitychange();
  assert.ok(!playing());
  document.hidden = false;
  document.visibilitychange();
  assert.ok(playing());
  observe(false);
  assert.ok(!playing());
  observe(true);
  location.hash = '#guide';
  loop.checked = false;
  loop.change();
  assert.ok(!playing());
  assert.ok(language.href.endsWith('zh-CN/?loop=0#guide'));
  loop.checked = true;
  loop.change();
  assert.ok(playing());
  motion.matches = true;
  motion.change();
  assert.ok(!playing());
});

test('music is opt-in and stops when hidden, offscreen or not looping', async () => {
  const {music, rhythm, loop, observe, document} = player();
  observe(true);
  assert.equal(rhythm.src, undefined);
  assert.equal(music['aria-pressed'], 'false');
  await music.click();
  assert.equal(rhythm.src, 'assets/peak-loop.mp3');
  assert.equal(rhythm.paused, false);
  document.hidden = true;
  document.visibilitychange();
  assert.equal(rhythm.paused, true);
  document.hidden = false;
  document.visibilitychange();
  assert.equal(music['aria-pressed'], 'false');
  await music.click();
  observe(false);
  assert.equal(rhythm.paused, true);
  observe(true);
  await music.click();
  loop.checked = false;
  loop.change();
  assert.equal(rhythm.paused, true);
  assert.equal(music.disabled, true);
  loop.checked = true;
  loop.change();
  assert.equal(rhythm.paused, true);
});

test('restart the picture when the audio clock starts, even after device buffering', async () => {
  const {music,rhythm,reel,observe} = player();
  observe(true);
  let restarts = 0;
  let value = reel.src;
  Object.defineProperty(reel, 'src', {get:()=>value, set(src) {value = src; restarts++;}});
  await music.click();
  rhythm.currentTime = 0;
  rhythm.playing();
  assert.equal(restarts, 0);
  rhythm.currentTime = 0.006;
  await new Promise(resolve => setTimeout(resolve, 30));
  assert.equal(restarts, 1);
  rhythm.currentTime = 4;
  rhythm.playing();
  assert.equal(restarts, 1);
  rhythm.currentTime = 0;
  rhythm.seeked();
  await music.click();
  rhythm.currentTime = 0.006;
  await new Promise(resolve => setTimeout(resolve, 30));
  assert.equal(restarts, 1);
});

test('a blocked or interrupted audio start cannot break the animation or a later click', async () => {
  const {music, rhythm, observe, reel, 'music-error':error} = player();
  observe(true);
  const play = rhythm.play;
  rhythm.play = () => Promise.reject(new Error('audio blocked'));
  await music.click();
  assert.ok(!error.hidden && rhythm.paused);
  assert.ok(reel.src.endsWith('peak-loop.webp'));
  let reject;
  rhythm.play = () => new Promise((_, fail) => { reject = fail; });
  const starting = music.click();
  await music.click();
  rhythm.play = play;
  await music.click();
  reject(new Error('interrupted'));
  await starting;
  assert.ok(error.hidden && !rhythm.paused);
  assert.equal(music['aria-pressed'], 'true');
  await music.click();
  assert.ok(rhythm.paused);
});

test('restore the opening still on animation failure and retry on request', () => {
  const {reel, observe, unavailable, retry} = player();
  observe(true);
  reel.error();
  assert.ok(!unavailable.hidden);
  assert.ok(reel.src.endsWith('opening.webp'));
  retry.click();
  assert.ok(unavailable.hidden);
  assert.ok(reel.src.endsWith('peak-loop.webp'));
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
  const chain = rhythm();
  const acts = [];
  for (let i = 1; i <= 80; i++) {
    strikePeak(chain, i / 8);
    if (i % 16 === 0) acts.push(dynamics(i / 8 + 0.1, chain).act);
  }
  assert.deepEqual(acts, [1, 2, 3, 4, 1]);
  for (let i = 0; i < 16; i++) strikePeak(chain, 12 + i / 8);
  assert.equal(dynamics(14, chain).act, 2);
  for (let i = 0; i < 16; i++) strikePeak(chain, 19 + i / 8);
  assert.equal(dynamics(21, chain).act, 1);
  const rapid = rhythm();
  for (let i = 0; i < 1024; i++) strikePeak(rapid, 1);
  assert.equal(rapid.contacts.length, 32);
  assert.equal(dynamics(1, rapid).full, 1);
  assert.equal(dynamics(1 + SHOT - 0.001, rapid).q, 1);
  assert.equal(dynamics(1 + SHOT, rapid).full, 1 + SHOT);
  assert.equal(dynamics(1.1, rapid).act, 1);
  assert.equal(dynamics(1.1 + SHOT, rapid).act, 2);
  assert.equal(dynamics(1 + SHOT * 2 + 0.01, rapid).q, 0);
});

test('all four releases fit in the particle buffer at the desktop demo cadence', () => {
  const source = ['stone', 'forge'].map(name =>
    readFileSync(new URL('../site/assets/peak/' + name + '.js', import.meta.url), 'utf8')
  ).join('\n');
  const { makeSparks, dynamics, rhythm, strikePeak } = runInNewContext(
    source + '\n({ makeSparks, dynamics, rhythm, strikePeak })'
  );
  const score = rhythm(), sparks = makeSparks();
  let count = 0;
  for (let frame = 0; frame < 540; frame++) {
    const time = frame / 60;
    while (count < 64 && count / 8 <= time) strikePeak(score, count++ / 8);
    const data = sparks(dynamics(time, score));
    assert.equal(data.length % 10, 0);
    assert.ok(data.byteLength < data.buffer.byteLength, 'particle buffer saturated');
    assert.ok(data.every(Number.isFinite));
  }
});

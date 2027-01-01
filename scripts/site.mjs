// One static template, two complete HTML pages. Never upload site/ or the repo.
import { appendFileSync, copyFileSync, lstatSync, mkdirSync, mkdtempSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = fileURLToPath(new URL('../', import.meta.url));
const source = join(root, 'site');
const routes = [
  { code: 'en', lang: 'en', locale: 'en_US', path: '', trial: 'en.html', glyphs: ['rift', 'peak'] },
  { code: 'zh', lang: 'zh-CN', locale: 'zh_CN', path: 'zh-CN/', trial: 'index.html', glyphs: ['lie', 'feng'] }
];
const effects = ['storm', 'blade', 'peak'];
const files = [
  'icon.png', 'icon.svg', 'favicon.ico', 'keyboom.svg', 'share.png', 'site.css', 'site.js', 'hero.js',
  'range.webp', 'corner.webp', 'charged.webp',
  'summit.webp', 'summit-small.webp', 'spark.webp', 'fault.webp', 'split.webp',
  ...routes.flatMap(route => route.glyphs.map(name => name + '.svg')),
  ...['trial.css', 'stone.js', 'mineral.js', 'light.js', 'forge.js', 'impact.js', 'play.js'].map(file => 'peak/' + file),
  ...effects.flatMap(name => [
    name + '-thumb.jpg', name + '.gif', 'poster-' + name + '.png',
    'panel-' + name + '.webp', 'panel-' + name + '-mobile.webp'
  ])
].map(file => 'assets/' + file);

const read = name => readFileSync(join(source, name), 'utf8');
const escape = s => s.replaceAll('&', '&amp;').replaceAll('<', '&lt;').replaceAll('>', '&gt;').replaceAll('"', '&quot;');

function template(name, values) {
  const html = read(name).replace(/\{\{(\w+)\}\}/g, (_, key) => {
    if (!Object.hasOwn(values, key)) throw Error('Missing translation: ' + key);
    return values[key];
  });
  if (html.includes('{{')) throw Error('Unresolved template in ' + name);
  return html;
}

function siteRoot(url) {
  if (!url) return '';
  const parsed = new URL(url);
  if (parsed.protocol !== 'https:' || /[?#\\\s]/.test(url) || parsed.username || parsed.password)
    throw Error('Invalid Pages URL');
  return parsed.href.replace(/\/?$/, '/');
}

function projectLink(repository) {
  if (!repository) return '';
  if (!/^[a-z0-9][a-z0-9-]*\/[a-z0-9_.-]+$/i.test(repository) || /\/\.{1,2}$/.test(repository))
    throw Error('Invalid repository');
  return '<a class="project" href="https://github.com/' + repository +
    '">GitHub <svg aria-hidden="true" viewBox="0 0 24 24"><path d="M6 18 18 6M6 6h12v12"/></svg></a>';
}

function metadata(base, route) {
  if (!base) return '';
  const home = escape(base + route.path);
  const links = ['<link rel="canonical" href="' + home + '">', '<meta property="og:url" content="' + home + '">'];
  for (const { lang, path } of [...routes, {lang: 'x-default', path: ''}])
    links.push('<link rel="alternate" hreflang="' + lang + '" href="' + escape(base + path) + '">');
  return links.join('\n  ');
}

function localized(route, words, base, repository) {
  const other = routes.find(item => item !== route);
  const assets = route.path ? '../assets/' : 'assets/';
  const t = {};
  for (const [key, value] of Object.entries(words)) {
    if (typeof value !== 'string' || !value.trim()) throw Error('Empty translation: ' + key);
    t[key] = escape(value);
  }
  const themes = effects.map(name => {
    const animation = t.animation.replace('%s', t[name]);
    const panel = t.panel.replace('%s', t[name]);
    return `<button type="button" data-theme="${name}" aria-pressed="${name === 'storm'}"
            data-animation="${animation}" data-how="${t[name + 'How']}" data-panel="${panel}" data-caption="${t[name + 'Caption']}">
            <img src="${assets}${name}-thumb.jpg" loading="lazy" alt="" width="112" height="73">
            <span>${t[name]}<small>${t[name + 'Short']}</small></span>
          </button>`;
  }).join('\n          ');
  const corners = ['tl','tr','bl','br'].map(pos =>
    `<button type="button" data-corner="${pos}" aria-label="${t[pos]}" aria-pressed="${pos === 'tr'}" title="${t[pos]}">
      <svg aria-hidden="true" viewBox="0 0 26 21"><rect x="1" y="1" width="24" height="19" rx="2"/>
        <rect x="${pos.endsWith('r') ? 15 : 4}" y="${pos.startsWith('t') ? 4 : 12}" width="7" height="5" fill="currentColor" stroke="none"/>
      </svg></button>`).join('');
  const values = {
    ...t, lang: route.lang, locale: route.locale, alternateLocale: other.locale, otherLang: other.lang,
    leftGlyph: route.glyphs[0], rightGlyph: route.glyphs[1], project: projectLink(repository),
    other: (route.path ? '../' : other.path) + (base ? '' : 'index.html'),
    share: base ? escape(base + 'assets/share.png') : assets + 'share.png',
    metadata: metadata(base, route), assets, themes, trial: assets + 'peak/' + route.trial,
    corners, stormPanel: t.panel.replace('%s', t.storm), stormAnimation: t.animation.replace('%s', t.storm)
  };
  return {
    [route.path + 'index.html']: template('index.html', values),
    ['assets/peak/' + route.trial]: template('assets/peak/index.html', values)
  };
}

// Check relative links from both nested previews and both homepages before upload.
function checkLinks(pages) {
  const known = new Set([...files, ...Object.keys(pages)]);
  const prefix = 'https://check.invalid/KeyBoom/';
  for (const [path, html] of Object.entries(pages)) {
    const url = new URL(path, prefix);
    const refs = [...html.matchAll(/(?:src|href)="([^"]+)"/g)].map(m => m[1]);
    for (const [, set] of html.matchAll(/srcset="([^"]+)"/g))
      refs.push(...set.split(',').map(item => item.trim().split(/\s/)[0]));
    for (const ref of refs) {
      if (ref.startsWith('https://')) continue;
      const target = new URL(ref, url);
      const name = target.origin + target.pathname + (target.pathname.endsWith('/') ? 'index.html' : '');
      const relative = name.slice(prefix.length);
      if (!name.startsWith(prefix) || !known.has(relative) || (target.hash &&
          target.hash !== '#corner' && !pages[relative]?.includes('id="' + target.hash.slice(1) + '"')))
        throw Error('Unknown page reference ' + ref + ' in ' + path);
    }
  }
}

export function build(repository, baseUrl) {
  const base = siteRoot(baseUrl);
  const pages = {};
  let keys;
  for (const route of routes) {
    const words = JSON.parse(read(route.code + '.json'));
    const names = Object.keys(words).sort().join(',');
    if (keys && names !== keys) throw Error('Translation keys differ');
    keys = names;
    Object.assign(pages, localized(route, words, base, repository));
  }
  // Bundle the five local modules for a Blob worker. This also works from a
  // file: preview where browsers cannot import a worker from a sibling file.
  const worker = ['stone', 'mineral', 'light', 'forge', 'worker']
    .map(name => read('assets/peak/' + name + '.js')).join('\n');
  pages['assets/renderer.js'] = 'const peakWorkerSource = ' + JSON.stringify(worker) + ';\n';
  checkLinks(pages);
  if (base) {
    const urls = routes.map(route => '  <url><loc>' + escape(base + route.path) + '</loc></url>');
    pages['sitemap.xml'] = ['<?xml version="1.0" encoding="UTF-8"?>',
      '<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">', ...urls, '</urlset>', ''].join('\n');
  }
  const target = join(root, 'target');
  mkdirSync(target, { recursive: true });
  const out = mkdtempSync(join(target, 'pages-'));
  for (const name of files) {
    const from = join(source, name);
    const info = lstatSync(from);
    if (!info.isFile() || !info.size) throw Error('Expected a non-empty file ' + from);
    const to = join(out, name);
    mkdirSync(dirname(to), { recursive: true });
    copyFileSync(from, to);
  }
  for (const [name, html] of Object.entries(pages)) {
    const to = join(out, name);
    mkdirSync(dirname(to), { recursive: true });
    writeFileSync(to, html);
  }
  return out;
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const { GITHUB_REPOSITORY, GITHUB_OUTPUT, PAGES_BASE_URL } = process.env;
  const directory = build(GITHUB_REPOSITORY, PAGES_BASE_URL);
  if (GITHUB_OUTPUT) appendFileSync(GITHUB_OUTPUT, 'directory=' + directory + '\n');
  for (const route of routes) console.log(route.lang, join(directory, route.path, 'index.html'));
}

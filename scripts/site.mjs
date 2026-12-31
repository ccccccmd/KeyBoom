// Build a clean Pages tree. No whole-directory copy of site, dist, or the repo.
import { appendFileSync, copyFileSync, lstatSync, mkdirSync, mkdtempSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = fileURLToPath(new URL('../', import.meta.url));
const assets = [
  'icon.png', 'icon.svg', 'keyboom.svg', 'favicon.ico', 'share.png',
  'site.css', 'site.js', 'motion/motion.css', 'motion/motion.js',
  'moments/lib.js', 'moments/moments.js',
  'moments/iris-opens/moment.css', 'moments/iris-opens/moment.js',
  ...['storm', 'blade'].flatMap(t => [
    t + '.jpg', t + '-mobile.jpg', t + '-thumb.jpg', t + '.mp4',
    'poster-' + t + '.png', 'panel-' + t + '.webp', 'panel-' + t + '-mobile.webp'
  ])
].map(f => 'assets/' + f);

export function prepare(html, repository, baseUrl) {
  if (repository) {
    if (!/^[a-z0-9_.-]+\/[a-z0-9_.-]+$/i.test(repository)) throw Error('Invalid repository');
    const url = 'https://github.com/' + repository;
    html = html.replace(/data-project href="[^"]+">[^<]+/g, 'data-project href="' + url + '">查看源码');
  }
  if (baseUrl) {
    const base = new URL(baseUrl);
    if (base.protocol !== 'https:' || base.search || base.hash || base.username || base.password) {
      throw Error('Invalid Pages URL');
    }
    const home = base.href.replace(/\/?$/, '/');
    html = html.replace('content="assets/share.png"', 'content="' + home + 'assets/share.png"')
      .replace('</head>', '  <link rel="canonical" href="' + home + '">\n</head>');
  }

  for (const [, ref] of html.matchAll(/(?:src|href|poster)="([^"]+)"/g)) {
    if (ref.startsWith('#') && html.includes('id="' + ref.slice(1) + '"')) continue;
    if (ref.startsWith('https://') || assets.includes(ref)) continue;
    throw Error('Unknown page reference ' + ref);
  }
  return html;
}

export function build(repository, baseUrl) {
  const source = join(root, 'site');
  const html = prepare(readFileSync(join(source, 'index.html'), 'utf8'), repository, baseUrl);
  const target = join(root, 'target');
  mkdirSync(target, { recursive: true });
  const out = mkdtempSync(join(target, 'pages-'));
  for (const name of assets) {
    const from = join(source, name);
    const file = lstatSync(from);
    if (!file.isFile() || !file.size) throw Error('Expected a non-empty file ' + from);
    const to = join(out, name);
    mkdirSync(dirname(to), { recursive: true });
    copyFileSync(from, to);
  }
  writeFileSync(join(out, 'index.html'), html);
  return out;
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const { GITHUB_REPOSITORY, GITHUB_OUTPUT, PAGES_BASE_URL } = process.env;
  const directory = build(GITHUB_REPOSITORY, PAGES_BASE_URL);
  if (GITHUB_OUTPUT) appendFileSync(GITHUB_OUTPUT, 'directory=' + directory + '\n');
  console.log('KeyBoom Pages', directory);
}

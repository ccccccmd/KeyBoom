// Render the homepage loop and README clips from the same 3D scene and 125 ms strike spacing as F7.
// Rendering high-resolution frames here keeps them out of the desktop build.
import { execFileSync } from 'node:child_process';
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { join } from 'node:path';

const output = 'target/peak-gallery';
const names = ['peak', 'peak-32', 'peak-48', 'peak-64'];
const fps = 25;
const frames = 2 * fps;
const impact = 20;
const poster = impact + 5;
const file = (name, i) => join(output, name, String(i).padStart(3, '0') + '.png');

async function paint() {
  const { chromium } = createRequire(import.meta.url)('playwright');
  const browser = await chromium.launch({
    executablePath: process.env.KEYBOOM_CHROMIUM || undefined,
    chromiumSandbox: true, headless: true,
    args: ['--enable-webgl', '--disable-background-networking']
  });
  try {
    const page = await browser.newPage();
    const source = ['stone', 'mineral', 'light', 'forge']
      .map(key => readFileSync('site/assets/peak/' + key + '.js', 'utf8')).join('\n');
    await page.setContent('<canvas id="art"></canvas><script>' + source +
      '\nconst gallery = peakRenderer(art);</script>');
    for (const [round, name] of names.entries()) {
      mkdirSync(join(output, name), { recursive: true });
      for (let i = 0; i < frames; i++) {
        const data = await page.evaluate(({round, time}) => {
          // Include the next bank of hits as the mountain closes. Start midway
          // through charging, so the final frame rolls into the next contact.
          const rhythm = rhythmAt(time, Array.from({length:32}, (_, k) => (k - 15) / 8));
          if (rhythm.act) rhythm.act = round + 1;
          const scene = dynamics(time, rhythm);
          // Lock the distant camera to make the two-second loop periodic.
          scene.yaw -= 0.038 * scene.drift;
          scene.tau = scene.drift = 0;
          scene.time += 2;
          gallery.render(scene, 960, 720, true, 1.25);
          if (gallery.gl.getError()) throw Error('WebGL draw failed');
          const frame = window.frameBuffer ||= document.createElement('canvas');
          if (frame.width !== art.width) {
            frame.width = art.width;
            frame.height = art.height;
          }
          const pen = frame.getContext('2d', {alpha:false});
          pen.fillStyle = '#000';
          pen.fillRect(0, 0, frame.width, frame.height);
          pen.drawImage(art, 0, 0);
          return frame.toDataURL('image/png').split(',')[1];
        }, {round, time:(i - impact) / fps});
        writeFileSync(file(name, i), Buffer.from(data, 'base64'));
      }
      console.log(name + ' rendered at 960 x 720');
    }
  } finally {
    await browser.close();
  }
}

if (!process.argv.includes('--encode-only')) await paint();
if (!process.argv.includes('--frames-only')) {
  for (const name of names) {
    const encode = args => execFileSync('ffmpeg', ['-nostdin', '-v', 'error', '-y', ...args], {stdio:'inherit'});
    if (name === 'peak') encode(['-i', file(name, 0), '-frames:v', '1', '-quality', '93',
      'site/assets/opening.webp']);
    encode(['-i', file(name, poster), '-frames:v', '1', '-quality', '93',
      'site/assets/poster-' + name + '.webp']);
    const input = ['-framerate', String(fps), '-i', join(output, name, '%03d.png'), '-frames:v', String(frames)];
    const filters = [
      'scale=640:480:flags=lanczos,split[p][v]',
      '[p]palettegen=max_colors=256:stats_mode=single[pal]',
      '[v][pal]paletteuse=new=1:dither=bayer:bayer_scale=4'
    ].join(';');
    encode([...input, '-filter_complex', filters, '-loop', '0', 'site/assets/' + name + '.gif']);
    encode([...input, '-vf', 'scale=768:576:flags=lanczos', '-c:v', 'libwebp_anim',
      '-quality', '82', '-loop', '0', 'site/assets/' + name + '-loop.webp']);
    console.log(name + ' encoded');
  }
}

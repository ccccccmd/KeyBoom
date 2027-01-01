// Optional authoring pass. Render from the same mesh and clock as the interactive
// preview, without launching the desktop application or capturing a user's screen.
const fs = require('node:fs');
const { chromium } = require('playwright');

async function render() {
  const browser = await chromium.launch({
    headless: true,
    executablePath: process.env.KEYBOOM_CHROMIUM || undefined,
    chromiumSandbox: true,
    args: ['--enable-webgl', '--disable-background-networking'],
  });
  try {
    const page = await browser.newPage();
    const shaders = ['stone', 'mineral', 'light', 'forge']
      .map(name => fs.readFileSync('site/assets/peak/' + name + '.js', 'utf8')).join('\n');
    await page.setContent('<canvas id="art"></canvas><script>' + shaders +
      '\nconst painter = peakRenderer(art);</script>');
    const logo = 'data:image/svg+xml;base64,' + fs.readFileSync('site/assets/keyboom.svg').toString('base64');
    const images = await page.evaluate(async logo => {
      const taps = Array.from({ length: NEEDED }, (_, i) => i * 0.15);
      const images = {};
      function draw(hit, delay, width) {
        painter.render(dynamics(taps[hit - 1] + delay, taps), width, width * 3 / 4, true, 1.25);
        if (painter.gl.getError()) throw Error('WebGL export failed');
      }
      function save(name, canvas, quality = 0.91) {
        const mime = name.endsWith('.webp') ? 'image/webp' : 'image/png';
        const url = canvas.toDataURL(mime, quality);
        if (!url.startsWith('data:' + mime)) throw Error('Missing encoder for ' + mime);
        images[name] = url.split(',')[1];
      }
      painter.render(dynamics(0, []), 1536, 1152, true, 1.25);
      save('summit.webp', art);
      draw(13, 0.071, 480);
      save('corner.webp', art);
      painter.render(dynamics(0, []), 1536, 1152, true, 1.25);
      const small = document.createElement('canvas');
      small.width = 800;
      small.height = 600;
      const brush = small.getContext('2d');
      brush.imageSmoothingQuality = 'high';
      brush.drawImage(art, 0, 0, 800, 600);
      save('summit-small.webp', small);
      for (const [name, hit, delay] of [
        ['spark', 1, 0.037], ['fault', 8, 0.079], ['charged', 13, 0.12], ['split', 16, 0.20],
      ]) {
        draw(hit, delay, 640);
        save(name + '.webp', art, 0.86);
      }

      // A language-neutral card for both READMEs, chat links and social previews.
      const card = document.createElement('canvas');
      card.width = 1280;
      card.height = 640;
      const pen = card.getContext('2d');
      const sky = pen.createRadialGradient(918, 296, 30, 918, 296, 802);
      sky.addColorStop(0, '#30231c');
      sky.addColorStop(0.52, '#121316');
      sky.addColorStop(1, '#090a0d');
      pen.fillStyle = sky;
      pen.fillRect(0, 0, 1280, 640);
      draw(16, 0.20, 1280);
      pen.imageSmoothingQuality = 'high';
      pen.drawImage(art, 464, 0, 854, 640);
      const wordmark = new Image(1760, 304);
      wordmark.src = logo;
      await wordmark.decode();
      pen.drawImage(wordmark, 60, 265, 456, 79);
      for (let i = 0; i < NEEDED; i++) {
        pen.fillStyle = i === 15 ? '#ff5732' : '#c58951';
        pen.fillRect(74 + 27 * i, 384, 22, 4);
      }
      save('share.png', card);
      return images;
    }, logo);
    for (const [name, data] of Object.entries(images)) {
      fs.writeFileSync('site/assets/' + name, Buffer.from(data, 'base64'));
    }
  } finally {
    await browser.close();
  }
}

render().catch(error => {
  console.error(error);
  process.exitCode = 1;
});

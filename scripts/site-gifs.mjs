// Optional website authoring. Inputs are the desktop renderer's offscreen
// exports (see docs/website.md). No screen capture or video player is needed.
import { execFileSync } from 'node:child_process';
import { join } from 'node:path';

const previews = process.argv[2] || 'target/preview';

function encode(name, input, scale, colors) {
  // A single palette keeps the shadow colours stable across each loop.
  const filters = [
    'fps=25,format=rgb24,' + scale + ',split[p][v]',
    '[p]palettegen=max_colors=' + colors + ':reserve_transparent=1[pal]',
    '[v][pal]paletteuse=dither=bayer:bayer_scale=4:diff_mode=rectangle'
  ].join(';');
  execFileSync('ffmpeg', [
    '-v', 'error', '-nostdin', '-y', ...input,
    '-filter_complex', filters, '-loop', '0', 'site/assets/' + name + '.gif'
  ], {stdio: 'inherit'});
}

// Keep the 4:3 corner effect centred in the same 16:9 frame as the full
// desktop effects. Omit the half second of empty capture after it closes.
encode('peak', [
  '-f', 'rawvideo', '-pixel_format', 'bgra', '-video_size', '240x180',
  '-framerate', '60', '-t', '3', '-i', 'target/peak-preview/peak.bgra'
], 'scale=288:216:flags=lanczos,pad=384:216:(ow-iw)/2:0:black', 192);

for (const name of ['storm', 'blade']) {
  encode(name, ['-i', join(previews, name + '.mkv')], 'scale=640:360:flags=lanczos', 256);
}

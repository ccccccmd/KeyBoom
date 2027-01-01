// Optional asset authoring only. The client loads BC3 directly, with no
// browser, video decoder or per-frame texture uploads. Run from the repo root
// with Playwright available to Node and Chromium installed.
const fs = require('node:fs');
const { chromium } = require('playwright');
const W = 240,
    H = 180,
    columns = 8;
const width = W * columns,
    height = H * 12;
// 20 shared tiles, then 19 per release. Sample more densely at impact
// and landing. Keep this list in sync with RELEASE_FRAMES in peak.rs.
const release = [0,1,2,3,4,6,8,11,14,17,19,20,21,22,23,25,29,35,41];
const dds = Buffer.alloc(128 + width * height);
dds.write('DDS ');
for (const [i, x] of [
    [4, 124],
    [8, 0x81007],
    [12, height],
    [16, width],
    [20, width * height],
    [76, 32],
    [80, 4],
    [108, 0x1000]
])
    dds.writeUInt32LE(x, i);
dds.write('DXT5', 84);

// Fit one four-colour RGB565 ramp to each block. Alpha has a separate
// eight-entry ramp. Input pixels and the final texture are premultiplied.
function block(p, offset) {
    let min = 255,
        max = 0;
    for (let i = 3; i < 64; i += 4) {
        min = Math.min(min, p[i]);
        max = Math.max(max, p[i]);
    }
    if (!max) return;
    dds[offset] = max;
    dds[offset + 1] = min;
    let bits = 0;
    for (let i = 15; i >= 0; i--) {
        const n = Math.round(((max - p[i * 4 + 3]) * 7) / Math.max(1, max - min));
        bits = bits * 8 + (n === 0 ? 0 : n === 7 ? 1 : n + 1);
    }
    dds.writeUIntLE(bits, offset + 2, 6);
    let low = 0,
        high = 0,
        lo = Infinity,
        hi = -1;
    for (let i = 0; i < 64; i += 4) {
        const v = p[i] + 1.5 * p[i + 1] + p[i + 2];
        if (v < lo) {
            lo = v;
            low = i;
        }
        if (v > hi) {
            hi = v;
            high = i;
        }
    }
    const a = [p[high], p[high + 1], p[high + 2]],
        b = [p[low], p[low + 1], p[low + 2]];
    const pack = (x) =>
        (Math.round((x[0] * 31) / 255) << 11) |
        (Math.round((x[1] * 63) / 255) << 5) |
        Math.round((x[2] * 31) / 255);
    const clamp = (v) => Math.max(0, Math.min(255, v));
    let best = Infinity;
    for (let pass = 0; pass < 3; pass++) {
        const ca = pack(a),
            cb = pack(b);
        const palette = [
            [ca >> 11, (ca >> 5) & 63, ca & 31],
            [cb >> 11, (cb >> 5) & 63, cb & 31],
            [],
            []
        ];
        for (let c = 0; c < 3; c++) {
            const scale = 255 / (c === 1 ? 63 : 31);
            const u = (palette[0][c] *= scale),
                v = (palette[1][c] *= scale);
            palette[2][c] = (2 * u + v) / 3;
            palette[3][c] = (u + 2 * v) / 3;
        }
        let aa = 0,
            ab = 0,
            bb = 0,
            idx = 0,
            error = 0;
        const ax = [0, 0, 0],
            bx = [0, 0, 0];
        for (let i = 0; i < 16; i++) {
            let d = Infinity,
                k = 0;
            for (let j = 0; j < 4; j++) {
                const pal = palette[j],
                    r = pal[0] - p[4 * i],
                    g = pal[1] - p[4 * i + 1],
                    z = pal[2] - p[4 * i + 2];
                const e = r * r + 1.3 * g * g + z * z;
                if (e < d) {
                    k = j;
                    d = e;
                }
            }
            idx |= k << (2 * i);
            error += d;
            const u = k === 0 ? 3 : k === 1 ? 0 : 4 - k,
                v = 3 - u;
            aa += u * u;
            ab += u * v;
            bb += v * v;
            for (let c = 0; c < 3; c++) {
                ax[c] += u * p[4 * i + c];
                bx[c] += v * p[4 * i + c];
            }
        }
        if (error >= best) break;
        best = error;
        dds.writeUInt16LE(ca, offset + 8);
        dds.writeUInt16LE(cb, offset + 10);
        dds.writeUInt32LE(idx >>> 0, offset + 12);
        const det = aa * bb - ab * ab;
        if (!det) break;
        for (let c = 0; c < 3; c++) {
            a[c] = clamp((3 * (ax[c] * bb - bx[c] * ab)) / det);
            b[c] = clamp((3 * (bx[c] * aa - ax[c] * ab)) / det);
        }
    }
}

function tile(frame, pixels) {
    const buf = new Uint8Array(64);
    for (let y = 0; y < H; y += 4)
        for (let x = 0; x < W; x += 4) {
            for (let r = 0; r < 4; r++)
                for (let c = 0; c < 4; c++) {
                    const u = x + c,
                        v = y + r;
                    const fade = Math.min(1, Math.min(u, W - 1 - u, v, H - 1 - v) / 8);
                    const i = (2 * (H - 1 - v) * W * 2 + u * 2) * 4;
                    const j = i + 8 * W;
                    for (let k = 0; k < 4; k++) {
                        const val =
                            (pixels[i + k] + pixels[i + 4 + k] + pixels[j + k] + pixels[j + 4 + k]) *
                            0.25;
                        buf[(r * 4 + c) * 4 + k] = Math.round(val * fade);
                    }
                }
            const column = (frame % columns) * W + x,
                row = (frame >> 3) * H + y;
            block(buf, 128 + width * row + column * 4);
        }
}

(async () => {
    const browser = await chromium.launch({
        headless: true,
        executablePath: process.env.KEYBOOM_CHROMIUM,
        chromiumSandbox: true,
        args: ['--enable-webgl', '--use-angle=d3d11', '--disable-background-networking']
    });
    try {
        const p = await browser.newPage();
        p.on('pageerror', (error) => console.error(error.message.slice(0, 600)));
        const scripts = ['stone', 'mineral', 'light', 'forge']
            .map((f) => fs.readFileSync('site/assets/peak/' + f + '.js', 'utf8'))
            .join('\n');
        await p.setContent(
            '<canvas id="art"></canvas><script>' +
                scripts +
                '\nconst painter=peakRenderer(art);</script>'
        );
        // The four release banks start at #20, #39, #58 and #77.
        // Contacts are live D3D instances, never baked into the next hit.
        for (let frame = 0; frame < 96; frame++) {
            const bytes = await p.evaluate(
                ({ frame, w, h, act, tick }) => {
                    const q = Math.min(1, frame / 16);
                    let scene = {
                        ...dynamics(0, []),
                        q,
                        lift: 0.068 * q ** 1.6,
                        gap: 0.004 + 0.024 * q * q,
                        yaw: -0.029 * q
                    };
                    if (frame > 16) {
                        scene = dynamics(tick / 60, Array(NEEDED).fill(0), true);
                        scene.act = act;
                    }
                    painter.render(scene, w, h, true, 1.4);
                    const gl = painter.gl,
                        pixels = new Uint8Array(w * h * 4);
                    gl.readPixels(0, 0, w, h, gl.RGBA, gl.UNSIGNED_BYTE, pixels);
                    if (gl.getError()) throw Error('WebGL readback failed');
                    let result = '';
                    for (let n = 0; n < pixels.length; n += 8192)
                        result += String.fromCharCode(...pixels.subarray(n, n + 8192));
                    return btoa(result);
                },
                { frame, w: W * 2, h: H * 2,
                  act: frame < 20 ? 1 : 1 + Math.floor((frame - 20) / release.length),
                  tick: frame < 20 ? frame - 16 : 4 + release[(frame - 20) % release.length] }
            );
            tile(frame, Buffer.from(bytes, 'base64'));
        }
        const cover = await p.evaluate(() => {
            painter.render(dynamics(beats.at(-1) + RELEASE_DELAY + 0.138), 1100, 600, false, 1.3);
            const canvas = document.createElement('canvas');
            canvas.width = 1440;
            canvas.height = 532;
            const ctx = canvas.getContext('2d');
            ctx.fillStyle = '#080c12';
            ctx.fillRect(0, 0, 1440, 532);
            ctx.drawImage(art, 414, -26);
            const shade = ctx.createLinearGradient(410, 0, 806, 0);
            shade.addColorStop(0, '#080c12');
            shade.addColorStop(1, '#080c1200');
            ctx.fillStyle = shade;
            ctx.fillRect(410, 0, 400, 532);
            function jpeg(source) {
                return source.toDataURL('image/jpeg', 0.94).split(',')[1];
            }
            return jpeg(canvas);
        });
        fs.writeFileSync('assets/peak.dds', dds);
        fs.writeFileSync('assets/peak.jpg', Buffer.from(cover, 'base64'));
        console.log('Baked 96 frames, BC3 bytes', dds.length - 128);
    } finally {
        await browser.close();
    }
})().catch((e) => {
    console.error(e);
    process.exitCode = 1;
});

// Ballistic launch with drag, slow levitation during compression.
function makeSparks() {
  const r = randomFrom(91366);
  const mote = Array.from({ length: 370 }, () => [r(), r(), r(), r(), r(), r(), r(), r()]);
  const out = new Float32Array(13000);
  return (s) => {
    let n = 0;
    function line(x, y, z, dx, dy, radius, red, g, b, k) {
      if (k < 0.002 || n + 10 > out.length) return;
      out[n++] = x - dx;
      out[n++] = y - dy;
      out[n++] = z;
      out[n++] = x;
      out[n++] = y;
      out[n++] = z;
      out[n++] = red * k;
      out[n++] = g * k;
      out[n++] = b * k;
      out[n++] = radius;
    }
    const age = s.snap,
      q = s.q,
      gold = smooth(0.42, 0.79, q + s.opening);
    for (let i = 0; i < mote.length; i++) {
      let [a, b, c, d, e, f, g, h] = mote[i];
      const side = b > 0.512 ? 1 : -1;
      if (i < 141) {
        const x = (a - 0.5) * 2.64 + 0.056 * sin(s.tau + c * TAU) + 0.078 * q * side;
        const y = (c - 0.5) * 1.75 + 0.06 * sin(s.tau * 2 + d * TAU) + 0.18 * q * b;
        const z = d * 1.15 - 0.56;
        let k =
          (0.029 + 0.22 * q) * (0.17 + 0.83 * pow(e, 3)) * (0.52 + 0.44 * sin(s.tau * 2 + f * TAU));
        k *= 1 - smooth(0.92, 1.33, Math.hypot(x, y));
        line(x, y, z, 0.003, 0.004 + 0.011 * q, 0.003 + 0.007 * h, 1.34, 0.66, 0.32, k);
      } else if (i < 217) {
        let v = (s.time * 0.49 + a) % 1,
          angle = d * TAU + v * 3.1;
        let x = sin(angle) * (0.32 + 0.8 * c) * (1 - 0.48 * v),
          y = -0.68 + 0.78 * v + 0.15 * sin(angle * 1.63);
        const z = cos(angle) * 0.61;
        let power = sin(v * PI) * q * q * (0.41 + 0.92 * e + 0.32 * s.ripple);
        line(
          x,
          y,
          z,
          0.019 * cos(angle),
          0.024 + 0.021 * b,
          0.0045 + 0.0027 * f,
          0.14 + gold * 1.53,
          0.66,
          1 - gold * 0.82,
          power,
        );
      } else if (age > 0 && age < 2.8) {
        const t = age - 0.083 * e;
        if (t <= 0) continue;
        const lifetime = 0.332 + 0.272 * d,
          height = lerp(-0.21, 0.42, h);
        const v = 1 - exp(-2.68 * t),
          dt = 0.027;
        const dx = side * (0.2 + 1.02 * a),
          dy = (c - 0.22) * 1.03;
        const x = 0.035 + dx * v,
          y = height + dy * v - 0.571 * t * t;
        let k =
          (1 - smooth(0.23, lifetime, t)) *
          (1 - smooth(0.8, 1.165, Math.hypot(x, y))) *
          (0.22 + 2.21 * f);
        line(
          x,
          y,
          0.53 + b * 0.36,
          dt * dx * (1 - v) * 2.68,
          dt * (dy * (1 - v) * 2.68 - 1.142 * t),
          0.003 + 0.006 * g,
          1.49,
          0.56,
          0.081,
          k,
        );
      }
    }
    // The front and back halves are depth tested against the actual peak.
    // Vary arc lengths, rather than flashing a complete circle per hit.
    const nova = s.act === 4 ? s.opening : 0;
    const orbit = smooth(0.16, 0.69, q) * (1 - 0.86 * s.clamp) *
      (1 - smooth(0, 0.107, age)) + nova;
    if (orbit > 0.001 && !s.calm) {
      const scale = 1 - 0.29 * s.clamp + 0.06 * nova;
      for (let band = 0; band < 2; band++) {
        const tilt = 0.315 + 0.156 * band + 0.08 * q + (band ? -0.74 : 0.22) * nova;
        const r = (1.09 + 0.105 * band) * scale;
        const ca = cos(tilt), sa = sin(tilt);
        const strength = orbit * (band ? smooth(0.47, 0.955, q) : 1);
        let x0, y0;
        for (let j = 0; j <= 108; j++) {
          const t = j / 108 * TAU, k = sin(t);
          const ux = cos(t) * r, uy = -k * (0.225 + 0.052 * band) * scale;
          const x = ca * ux - sa * uy, y = sa * ux + ca * uy - 0.085;
          const pulse = 0.5 + 0.5 * cos(2 * t + q * 4 + (s.speed || 0) * 1.76 + band * 2.7 + nova * 1.8);
          const intensity = (0.105 + 2.12 * pulse ** 4) * strength * (0.66 + 0.32 * k);
          if (j) {
            const warm = band === 0;
            line(x, y, 0.82*k, x-x0, y-y0, 0.013 + 0.009 * pulse, warm ? 1.95 : 0.14,
              warm ? 0.85 : 1.08, warm ? 0.18 : 2.2, intensity);
          }
          x0 = x; y0 = y;
        }
      }
    }
    // A separate ballistic fan per tap. Keep the previous fan alive
    // when the next one starts, even with very fast successive edits.
    for (const hit of s.hits) {
      const { x, y, age: t, id } = hit;
      const side = id % 2 ? 1 : -1;
      const mix = smooth(7, 13, id);
      let px = x + s.yaw * 0.201,
        py = y + s.lift - 0.043;
      for (let k = 0; k < 19; k++) {
        const [a, b, c, d, e, f, g, h] = mote[(id * 19 + k) % mote.length];
        const spread = k < 12 ? (a - 0.5) * 1.63 : (a - 0.5) * 4.78;
        let angle = spread + 0.18 + side * 0.34;
        const l = 0.091 + (0.34 + 0.14 * s.speed) * pow(b, 1.67);
        let at = 1 - exp(-t * 13.6),
          falloff = 1 - smooth(0.034, 0.132 + 0.263 * c, t);
        const vx = cos(angle) * l * side,
          vy = sin(angle) * l;
        const z = 0.65 + e * 0.16;
        let x1 = px + vx * at,
          y1 = py + vy * at - 0.51 * t * t;
        const len = Math.min(at + 0.045, (0.22 + 0.35 * g) * exp(-t * 15) + 0.018);
        line(
          x1,
          y1,
          z,
          vx * len,
          vy * len - 0.012 * t,
          0.0045 + 0.008 * h,
          0.22 + mix * 1.54,
          1 - mix * 0.39,
          1.76 - mix * 1.49,
          (1.35 + 2.55 * f) * falloff,
        );
      }
    }
    if (age >= 0 && age < 1.3) {
      // Shock front. Fast moving thin needles lead the fragments.
      for (let i = 0; i < 217; i++) {
        let [a, b, c, d, e, f, g, h] = mote[i];
        let t = age - 0.079 * e;
        if (t < 0) continue;
        let length = 0.3 + 0.95 * b;
        let theta = a * TAU;
        if (i < 104) theta = (i % 2 === 0 ? 0 : PI) + (a - 0.5) * 0.63 + 0.17;
        let u = 1 - exp(-t * (7.1 + g * 4.3)),
          v = length * u;
        let dx = cos(theta),
          dy = sin(theta) * 0.791;
        let x = 0.026 + dx * v,
          y = 0.089 + dy * v - 0.345 * t * t;
        let trail = Math.min(v + 0.015, 0.018 + (i < 49 ? 0.33 : 0.155) * exp(-t * 6.4));
        let glow = (1 - smooth(0.076, 0.238 + 0.241 * f, t)) * (1 - smooth(0.91, 1.26, Math.hypot(x, y)));
        line(
          x,
          y,
          0.56 + 0.24 * d,
          dx * trail,
          dy * trail - 0.024 * t,
          0.0024 + 0.008 * g,
          1.64,
          0.39 + 0.46 * c,
          0.11 + 0.18 * c,
          (0.67 + 2.11 * h) * glow,
        );
      }
    }
    return out.subarray(0, n);
  };
}
function peakRenderer(canvas) {
  const gl = canvas.getContext("webgl2", {
    alpha: true,
    premultipliedAlpha: true,
    antialias: false,
    preserveDrawingBuffer: true,
    powerPreference: "low-power",
  });
  if (!gl) throw new Error("需要浏览器支持 WebGL 2");
  const float = !!gl.getExtension("EXT_color_buffer_float") && !!gl.getExtension("EXT_float_blend");
  // Queue every program before the first synchronous status query. This lets
  // the driver compile in parallel with mesh and texture generation.
  const programs = [];
  function shader(type, src) {
    let s = gl.createShader(type);
    gl.shaderSource(s, src);
    gl.compileShader(s);
    return s;
  }
  function pipeline(v, f) {
    const p = gl.createProgram();
    let a = shader(gl.VERTEX_SHADER, v),
      b = shader(gl.FRAGMENT_SHADER, f);
    gl.attachShader(p, a);
    gl.attachShader(p, b);
    gl.linkProgram(p);
    programs.push([p, a, b]);
    let cache = {};
    function loc(k) {
      if (cache[k] === undefined) cache[k] = gl.getUniformLocation(p, k);
      return cache[k];
    }
    return {
      use() {
        gl.useProgram(p);
      },
      vec(k, ...v) {
        gl.uniform4f(loc(k), ...v);
      },
      int(k, t) {
        gl.uniform1i(loc(k), t);
      },
      num(k, t) {
        gl.uniform1f(loc(k), t);
      },
    };
  }
  const land = pipeline(mountainVert, mountainFrag);
  const sky = pipeline(fullVert, skyFrag),
    flare = pipeline(fullVert, flareFrag);
  const spark = pipeline(streakVert, streakFrag),
    down = pipeline(fullVert, downFrag),
    fx = pipeline(fullVert, finishFrag);
  const data = stoneData();
  const sparkData = makeSparks();
  function verts(array, layout, instanced = false) {
    let vao = gl.createVertexArray();
    gl.bindVertexArray(vao);
    const vbo = gl.createBuffer();
    gl.bindBuffer(gl.ARRAY_BUFFER, vbo);
    gl.bufferData(gl.ARRAY_BUFFER, array, instanced ? gl.STREAM_DRAW : gl.STATIC_DRAW);
    const stride = layout.reduce((a, b) => a + b) * 4;
    let offset = 0;
    for (let i = 0; i < layout.length; i++) {
      gl.enableVertexAttribArray(i);
      gl.vertexAttribPointer(i, layout[i], gl.FLOAT, false, stride, offset);
      if (instanced) gl.vertexAttribDivisor(i, 1);
      offset += 4 * layout[i];
    }
    return { vao, vbo };
  }
  const rock = verts(data.vertices, [3, 2, 3, 3, 3, 1]);
  const normals = gl.createBuffer();
  gl.bindBuffer(gl.ARRAY_BUFFER, normals);
  gl.bufferData(gl.ARRAY_BUFFER, data.normals, gl.STATIC_DRAW);
  gl.enableVertexAttribArray(6);
  gl.vertexAttribPointer(6, 3, gl.FLOAT, false, 0, 0);
  data.normals = null;
  const indices = gl.createBuffer();
  gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, indices);
  gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, data.indices, gl.STATIC_DRAW);
  const indexCount = data.indices.length;
  const dots = verts(13500 * 4, [3, 3, 4], true);
  gl.bindVertexArray(null);
  function bind(tex, id = 0) {
    gl.activeTexture(gl.TEXTURE0 + id);
    gl.bindTexture(gl.TEXTURE_2D, tex);
  }
  function texture(img, w, h, repeat = false) {
    const tx = gl.createTexture();
    bind(tx);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, img ? gl.LINEAR_MIPMAP_LINEAR : gl.LINEAR);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
    for (let address of [gl.TEXTURE_WRAP_S, gl.TEXTURE_WRAP_T])
      gl.texParameteri(gl.TEXTURE_2D, address, repeat ? gl.REPEAT : gl.CLAMP_TO_EDGE);
    if (img && img.width) gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, img);
    else
      gl.texImage2D(
        gl.TEXTURE_2D,
        0,
        !img && float ? gl.RGBA16F : gl.RGBA8,
        w,
        h,
        0,
        gl.RGBA,
        !img && float ? gl.HALF_FLOAT : gl.UNSIGNED_BYTE,
        img,
      );
    if (img) gl.generateMipmap(gl.TEXTURE_2D);
    return tx;
  }
  const tile = texture(makeStoneTile(data.noise), 512, 512, true),
    veinA = texture(veins(42)),
    veinB = texture(veins(1164));
  for (const [program, vs, fs] of programs) {
    if (!gl.getProgramParameter(program, gl.LINK_STATUS)) {
      throw new Error([gl.getShaderInfoLog(vs), gl.getShaderInfoLog(fs), gl.getProgramInfoLog(program)].filter(Boolean).join("\n"));
    }
    gl.deleteShader(vs);
    gl.deleteShader(fs);
  }
  programs.length = 0;
  data.vertices = null;
  data.indices = null;
  function buffer(w, h, z = false) {
    const tex = texture(null, w, h),
      fbo = gl.createFramebuffer();
    gl.bindFramebuffer(gl.FRAMEBUFFER, fbo);
    gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, tex, 0);
    let depth = null;
    if (z) {
      depth = gl.createRenderbuffer();
      gl.bindRenderbuffer(gl.RENDERBUFFER, depth);
      gl.renderbufferStorage(gl.RENDERBUFFER, gl.DEPTH_COMPONENT24, w, h);
      gl.framebufferRenderbuffer(gl.FRAMEBUFFER, gl.DEPTH_ATTACHMENT, gl.RENDERBUFFER, depth);
    }
    if (gl.checkFramebufferStatus(gl.FRAMEBUFFER) !== gl.FRAMEBUFFER_COMPLETE)
      throw Error("无法建立离屏缓冲区");
    return { tex, fbo, w, h, depth };
  }
  let levels = [],
    W = 0,
    H = 0,
    scale = 0;
  function resize(w, h, s) {
    if (w === W && h === H && scale === s) return;
    W = canvas.width = w;
    H = canvas.height = h;
    scale = s;
    for (const { tex, fbo, depth } of levels) {
      gl.deleteTexture(tex);
      gl.deleteFramebuffer(fbo);
      if (depth) gl.deleteRenderbuffer(depth);
    }
    levels = [];
    for (let i = 0; i < 6; i++) {
      let k = s / (1 << i);
      levels.push(buffer(Math.max(2, Math.round(w * k)), Math.max(2, Math.round(h * k)), i === 0));
    }
  }
  const drawFull = () => gl.drawArrays(gl.TRIANGLES, 0, 3);
  function target({ fbo, w, h }) {
    gl.bindFramebuffer(gl.FRAMEBUFFER, fbo);
    gl.viewport(0, 0, w, h);
  }
  function render(s, w = 1000, h = 750, compact = false, ss = 1) {
    resize(w, h, ss);
    const extent = Math.max(compact ? 1.107 : 1.19, (1.425 * h) / w);
    function set(p) {
      p.use();
      p.vec("motion", s.time, s.q, s.heat, s.lift);
      p.vec("event", s.gap, s.yaw, s.snap, s.opening);
      p.vec("motion2", s.clamp, s.ripple, s.drift, s.tau);
      p.num("cadence", s.speed);
      p.num("act", s.act || 0);
      const hit = s.hits.at(-1);
      p.vec("hammer", s.push, hit?.x ?? 0, hit?.y ?? 0, hit?.age ?? 1);
      p.vec("view", h / w / extent, 1 / extent, compact ? 1 : 0, s.calm ? 0 : h);
      p.int("stone", 0);
    }
    target(levels[0]);
    gl.depthMask(true);
    gl.clear(gl.DEPTH_BUFFER_BIT);
    gl.disable(gl.DEPTH_TEST);
    gl.disable(gl.BLEND);
    bind(tile);
    bind(veinA, 1);
    bind(veinB, 2);
    set(sky);
    drawFull();
    gl.enable(gl.DEPTH_TEST);
    set(land);
    land.int("veinL", 1);
    land.int("veinR", 2);
    gl.bindVertexArray(rock.vao);
    // The eruption and corona separate the same 3-D mesh into three
    // oblique shelves. Extra passes are confined to the open part of a shot.
    const strata = (s.act === 2 || s.act === 4) && s.opening > 0.001 && s.snap < 0.38;
    for (let slab = strata ? -1 : 0; slab <= (strata ? 1 : 0); slab++) {
      land.num("slab", slab);
      gl.drawElements(gl.TRIANGLES, indexCount, gl.UNSIGNED_INT, 0);
    }
    gl.depthMask(false);
    gl.enable(gl.BLEND);
    gl.blendFunc(gl.ONE, gl.ONE);
    if (!s.calm) {
      const particles = sparkData(s);
      gl.bindVertexArray(dots.vao);
      gl.bindBuffer(gl.ARRAY_BUFFER, dots.vbo);
      gl.bufferSubData(gl.ARRAY_BUFFER, 0, particles);
      set(spark);
      gl.drawArraysInstanced(gl.TRIANGLE_STRIP, 0, 4, particles.length / 10);
    }
    gl.bindVertexArray(null);
    gl.disable(gl.DEPTH_TEST);
    if (s.q > 0.001 || s.hits.length) {
      set(flare);
      drawFull();
    }
    gl.disable(gl.BLEND);
    down.use();
    down.int("src", 0);
    for (let i = 1; i < levels.length; i++) {
      target(levels[i]);
      bind(levels[i - 1].tex);
      down.num("first", i === 1 ? 1 : 0);
      drawFull();
    }
    target({ fbo: null, w, h });
    set(fx);
    ["src", "soft", "glow", "air", "cloud", "haze"].forEach((key, j) => {
      bind(levels[j].tex, j);
      fx.int(key, j);
    });
    drawFull();
  }
  return { render, gl, float, indexCount };
}

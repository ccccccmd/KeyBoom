// KeyBoom · 裂峰觉醒  |  geometry, geology and deterministic time
const PI = Math.PI,
  TAU = PI * 2,
  sin = Math.sin,
  cos = Math.cos,
  exp = Math.exp,
  pow = Math.pow;
const sat = (x) => Math.min(1, Math.max(0, x)),
  lerp = (x, y, t) => x + (y - x) * t;
function smooth(a, b, x) {
  const k = sat((x - a) / (b - a));
  return k * k * (3 - 2 * k);
}
function randomFrom(n = 79241) {
  return () => {
    n = (1664525 * n + 1013904223) >>> 0;
    return n / 4294967296;
  };
}
const LOOP = 7.6,
  NEEDED = 16,
  RELEASE_DELAY = 4 / 60,
  RELEASE_TAIL = 43 / 60,
  DECAY_START = 2,
  DECAY_END = 4.5,
  HIT_TAIL = 0.436;
const beats = [
  0.58, 1.11, 1.55, 1.99, 2.37, 2.72, 3.05, 3.33, 3.6, 3.82, 4.05, 4.26, 4.45, 4.64, 4.82, 5.0,
];
// One clock for contact, one for the split. A burst consumes 16 taps, never
// the taps arriving while it plays. Even a synthetic flood can schedule at
// most one more burst. No key, text or input target is part of this state.
const SHOT = RELEASE_DELAY + RELEASE_TAIL;
function rhythm() {
  return { last: -Infinity, full: -Infinity, queued: -Infinity, count: 0, round: 0, act: 0, queuedAct: 0, contacts: [] };
}
function decay(count, age) {
  return count * (1 - smooth(DECAY_START, DECAY_END, age));
}
function burstAt(state, time) {
  return state.queued > state.full && time >= state.queued ? state.queued : state.full;
}
function strikePeak(state, at) {
  if (at - state.last >= DECAY_END) state.round = 0;
  if (state.queued > state.full && at >= state.queued) state.act = state.queuedAct;
  state.count = Math.ceil(decay(state.count, at - state.last)) + 1;
  state.last = at;
  state.full = burstAt(state, at);
  const id = state.count;
  if (id === NEEDED) {
    // One pending release at most. Do not mutate the current shot when
    // the next bank fills earlier than the landing.
    const act = state.round + 1;
    if (at >= state.full + SHOT) {
      state.full = at;
      state.act = act;
    } else if (state.queued <= state.full) {
      state.queued = state.full + SHOT;
      state.queuedAct = act;
    }
    state.round = (state.round + 1) % 4;
    state.count = 0;
  }
  while (state.contacts.length &&
         (at - state.contacts[0].at >= HIT_TAIL || state.contacts.length >= 32))
    state.contacts.shift();
  state.contacts.push({ at, id });
}
function rhythmAt(time, taps) {
  const state = rhythm();
  for (const at of taps) {
    if (at > time) break;
    strikePeak(state, at);
  }
  return state;
}
function charge(s) {
  return s.n;
}

function dynamics(time, taps = beats, bake = false) {
  const state = Array.isArray(taps) ? rhythmAt(time, taps) : taps;
  const latest = time - state.last,
    full = burstAt(state, time),
    releasing = time < full + SHOT,
    act = releasing ? (state.queued > state.full && time >= state.queued ? state.queuedAct : state.act) : 0,
    delay = act === 4 ? 0.1 : RELEASE_DELAY,
    snap = releasing ? time - full - delay : -8;
  let sum = decay(state.count, latest),
    strike = 0,
    push = 0,
    speed = 0;
  const n = Math.ceil(sum) || (releasing ? NEEDED : 0);
  const hits = [];
  if (!bake) for (const { at, id } of state.contacts) {
    const t = time - at;
    if (t >= HIT_TAIL) continue;
    // A following hit pushes the fresh seam even during the old split.
    if (at > full && id <= state.count) sum -= 1 - smooth(-0.012, 0.135, t);
    strike += 9 * t * exp(-9.3 * t) * 2.72;
    const j = Math.max(0, t - 0.012);
    push += sat((t + 0.007) / 0.019) * cos(j * 51) * exp(-j * 20);
    speed += 1 - smooth(0.04, HIT_TAIL, t);
    const y = -0.568 + id * 0.071;
    const x = y > 0.15 ? 0.405 * (y - 0.15) - 0.016
      : y > -0.072 ? -0.016 + (0.15 - y) * 0.846 : 0.173 + (0.072 + y) * 0.612;
    hits.push({ x, y, age: t, id });
  }
  const rest = 1 - smooth(0.288, 0.656, snap);
  const next = state.queued > time ? 1 : sat(sum / NEEDED);
  const q = releasing ? lerp(next, 1, rest) : next;
  // Four frames of compression, ballistic separation, a brief hang and
  // accelerating closure. The two banks meet before the last sparks fall.
  const clamp = smooth(-delay, -0.009, snap) * (1 - smooth(0, 0.046, snap));
  const flight = sat(snap / 0.146);
  const fall = pow(sat((snap - 0.224) / 0.151), 2.4);
  const opening = (1 - pow(1 - flight, 3.25)) * (1 - fall);
  const impact = Math.max(0, snap - 0.375);
  const rebound = sin(impact * 42) * exp(-impact * 21);
  const settle = smooth(0.344, 0.38, snap) * (1 - smooth(0.38, 0.51, snap));
  const heat = smooth(-0.012, 0.049, snap) * (1 - smooth(0.12, 0.368, snap)) + 0.22 * settle;
  const recoil = opening * sin(Math.max(0, snap) * 21) * exp(-Math.max(0, snap) * 7);
  const fire = Math.max(0, opening + 0.245 * recoil + 0.15 * rebound);
  push = Math.min(1.12, Math.max(-0.42, push));
  const lift =
    pow(q, 1.6) * 0.068 - 0.083 * clamp + 0.03 * fire + 0.052 * recoil -
    0.038 * settle + 0.047 * rebound - 0.034 * push;
  const gap = 0.004 + 0.024 * q * q - 0.024 * clamp + 0.152 * fire + 0.009 * push;
  for (const hit of hits) {
    if (releasing) hit.x += (hit.id % 2 ? 1 : -1) * gap;
  }
  const tau = bake ? 0 : (time * TAU) / LOOP;
  const t = sin(tau);
  const yaw = 0.038 * t - 0.029 * q + 0.034 * opening;
  return {
    act,
    time, q, n, heat, lift, gap, yaw, snap, opening: fire, clamp, push, hits,
    ripple: Math.min(1.55, strike),
    speed: sat((speed - 1) / 1.4),
    latest, drift: t, tau, full,
  };
}

function stoneData() {
  const R = randomFrom(132389),
    table = Float32Array.from({ length: 256 * 256 }, () => R() * 2 - 1);
  function noise(x, y) {
    const i = Math.floor(x),
      j = Math.floor(y),
      u = x - i,
      v = y - j;
    let a = u * u * (3 - 2 * u),
      b = v * v * (3 - 2 * v),
      i1 = (i + 1) & 255;
    const j0 = (j & 255) * 256,
      j1 = ((j + 1) & 255) * 256;
    return lerp(
      lerp(table[j0 + (i & 255)], table[j0 + i1], a),
      lerp(table[j1 + (i & 255)], table[j1 + i1], a),
      b,
    );
  }
  // The displaced front, back, inner cliff and outer ridge of each peak are
  // built together. The two fracture lips share one sheared fault line.
  const lm = [
    [-0.755, -0.236],
    [-0.695, -0.385],
    [-0.57, -0.47],
    [-0.515, -0.651],
    [-0.424, -0.68],
    [-0.362, -0.86],
    [-0.277, -0.968],
    [-0.133, -0.819],
    [-0.052, -0.782],
    [0.241, -0.559],
    [0.291, -0.427],
    [0.437, -0.366],
    [0.536, -0.212],
    [0.713, -0.106],
    [0.861, 0.026],
  ];
  const rm = [
    [-0.668, -0.109],
    [-0.625, 0.086],
    [-0.55, 0.171],
    [-0.483, 0.413],
    [-0.4, 0.495],
    [-0.393, 0.635],
    [-0.31, 0.762],
    [-0.27, 0.93],
    [-0.143, 0.82],
    [0.02, 0.692],
    [0.141, 0.578],
    [0.195, 0.461],
    [0.31, 0.398],
    [0.4, 0.301],
    [0.552, 0.217],
  ];
  const seamKey = [
    [-0.755, -0.236],
    [-0.668, -0.14],
    [-0.45, -0.066],
    [-0.263, 0.058],
    [-0.072, 0.173],
    [0.147, -0.016],
    [0.278, 0.037],
    [0.497, 0.131],
    [0.552, 0.172],
    [0.69, 0.128],
    [0.861, 0.026],
  ];
  function at(a, y) {
    for (let i = 1; i < a.length; i++)
      if (y <= a[i][0])
        return lerp(a[i - 1][1], a[i][1], sat((y - a[i - 1][0]) / (a[i][0] - a[i - 1][0])));
    return a[a.length - 1][1];
  }
  function fault(y) {
    return (
      at(seamKey, y) +
      0.012 * noise(y * 19, 48) +
      0.006 * noise(y * 53, 76) +
      0.003 * noise(y * 146, 172)
    );
  }
  // Allocate the upload buffers once. Each bank has three grids (face,
  // fault and rim). A shard has two rings of 5–7 vertices and two tips.
  const nx = 134,
    ny = 210,
    cliff = 16,
    rim = 5;
  const rubble = 173,
    splinters = 86,
    satellites = 22,
    pieces = rubble + splinters + satellites;
  const columns = nx + cliff + rim;
  const maxVertices = 2 * (ny + 1) * (columns + 3) + pieces * (2 * 7 + 2);
  const maxTriangles = 2 * ny * columns * 2 + pieces * 7 * 4;
  const verts = new Float32Array(maxVertices * 15);
  const idx = new Uint32Array(maxTriangles * 3);
  let vertexCount = 0,
    indexCount = 0;
  // position, material coords, field (signed bank, crystal, height), pivot,
  // axis of unbinding, angular velocity and random phase per piece.
  function vertex(p, u, v, s, mat, ao, pivot, axis, seed) {
    const k = vertexCount++,
      i = k * 15;
    verts.set(p, i);
    verts[i + 3] = u;
    verts[i + 4] = v;
    verts[i + 5] = s;
    verts[i + 6] = mat;
    verts[i + 7] = ao;
    if (pivot) {
      verts.set(pivot, i + 8);
      verts.set(axis, i + 11);
      verts[i + 14] = seed;
    }
    return k;
  }
  function triangle(a, b, c) {
    idx[indexCount++] = a;
    idx[indexCount++] = b;
    idx[indexCount++] = c;
  }
  function cell(a, b, c, d, flip = false) {
    triangle(a, b, flip ? c : d);
    triangle(flip ? b : a, d, c);
  }
  for (const side of [-1, 1]) {
    const shape = side < 0 ? lm : rm,
      low = shape[0][0],
      top = shape[shape.length - 1][0];
    const seed = side * 45 + 62;
    const inner = [],
      outer = [];
    for (let j = 0; j <= ny; j++) {
      const v = j / ny,
        y = lerp(low, top, v),
        envelope = pow(Math.max(0, sin(v * PI)), 0.61);
      const jx = seed + y * 8;
      let innerX = fault(y) + side * (0.003 + Math.max(0, y - 0.328) * (side < 0 ? 0 : 0.186));
      const shoulder =
        at(shape, y) +
        envelope *
          (0.029 * noise(jx, 7) +
            0.011 * noise(2.4 * jx, 6) +
            0.009 * noise(5.13 * jx, 1) +
            0.004 * noise(21 * jx, 8));
      const width = Math.max(0.002, (shoulder - innerX) * side);
      const edgeZ = (0.267 + 0.038 * noise(y * 4.9, 9) + 0.009 * noise(y * 38, 78)) * envelope;
      for (let i = 0; i <= nx; i++) {
        const u = i / nx,
          mid = sin(PI * u) * envelope;
        const su = u + ((mid * (R() - 0.5)) / nx) * 0.64;
        let x = innerX + side * su * width;
        const ry = y + ((mid * (R() - 0.5)) / ny) * 0.96;
        // Large planes, tilted basalt strata, step faults and flutes.
        const shear = x * side + 0.55 * ry,
          bend = noise(shear * 7 + seed, ry * 4);
        const a = shear + 0.041 * bend + 0.019 * noise(x * 22, ry * 13);
        let crag =
          0.057 * noise(a * 6 + seed, ry * 3) - 0.067 * Math.abs(noise(10 * a + seed, ry * 3.6));
        crag +=
          0.052 * noise(16 * a + seed, ry * 5) +
          0.032 * noise(29 * a + seed, ry * 8) +
          0.017 * noise(64 * a, ry * 24 + seed);
        crag += 0.008 * noise(120 * a, ry * 68) + 0.003 * noise(220 * a, ry * 155);
        const ridge = Math.max(0, 1 - Math.abs(su - 0.34 - 0.084 * bend) * 3.4);
        const strata = noise(6 * shear + seed, 18 * ry + side * x * 12);
        const layer = 0.017 * Math.tanh(strata * 13);
        const toe = 1 - smooth(-0.42, -0.165, y);
        const baseline = lerp(edgeZ, 0.014 * envelope, su);
        const m = pow(Math.max(0, mid), 0.64);
        let z =
          baseline +
          (0.17 +
            ridge * 0.091 +
            crag +
            0.68 * layer +
            0.056 * Math.max(0, 1 - Math.abs(shear - 0.53) * 18)) *
            m;
        z -= toe * mid * 0.059;
        let px = x + (0.018 * noise(ry * 12, 13 * su + seed) + 0.004 * noise(70 * x, 83 * ry)) * mid;
        const py = ry + mid * (0.015 * noise(13 * x, ry * 11) + 0.004 * noise(48 * a, ry * 64));
        const ao =
          (0.72 + 1.3 * crag + 0.27 * ridge + 0.065 * bend) * (0.46 + 0.54 * smooth(-0.47, -0.17, y));
        const p = [px, py, z];
        const k = vertex(p, su, v, side, 0, ao);
        if (i === 0) inner.push(p);
        if (i === nx) outer.push(p);
        if (i && j) cell(k - nx - 2, k - nx - 1, k - 1, k, R() > 0.51);
      }
    }
    // Broken, layered interior of the fault. The cliffs recede toward
    // the shared luminous core instead of stretching a flat decal.
    for (let edge of [inner, outer]) {
      const onFault = edge === inner,
        cols = onFault ? cliff : rim;
      for (let j = 0; j <= ny; j++) {
        const [x, y, z] = edge[j],
          a = sin((PI * j) / ny);
        for (let k = 0; k <= cols; k++) {
          let f = k / cols,
            n = noise(f * 7 + seed, y * 41);
          const dx = onFault ? -side * (0.045 * f + 0.027 * n * f) * a : -side * f * 0.073 * a;
          const d = vertex(
            [x + dx, y + 0.009 * f * n, lerp(z, -0.224 * a, f)],
            f,
            j / ny,
            side,
            onFault ? 1 : 2,
            0.5 + 0.28 * n,
          );
          if (k && j) cell(d - cols - 2, d - cols - 1, d - 1, d);
        }
      }
    }
  }
  // Shards are asymmetric closed polyhedra, independently translated and
  // rotated. Hero stones and fine gravel have different momentum.
  const addShard = (p, sc, elong, ang, axis, seed, mat, side) => {
    let [x, y, z] = p,
      count = 5 + Math.floor(R() * 3),
      ca = cos(ang),
      sa = sin(ang);
    const add = (a, b, c, u, v, ao) => {
      a *= sc;
      b *= sc * elong;
      c *= sc * 0.82;
      return vertex(
        [x + a * ca - b * sa, y + b * ca + a * sa, z + c],
        u,
        v,
        side,
        mat,
        ao,
        p,
        axis,
        seed,
      );
    };
    const start = vertexCount;
    for (let j = 0; j < 2; j++) {
      for (let i = 0; i < count; i++) {
        let th = (i / count) * TAU + j * 0.17,
          rad = 0.67 + 0.46 * R();
        add(
          rad * cos(th),
          j - 0.52 + (R() - 0.5) * 0.38,
          rad * sin(th),
          i / count,
          0.16 + j * 0.61,
          0.4 + 0.45 * R(),
        );
      }
    }
    const b = add(-0.34, -0.83 - R() * 0.52, 0.1, 0.5, 0, 0.45),
      t = add(0.15, 0.92 + R() * 0.36, 0.05, 0.5, 1, 0.97);
    for (let i = 0; i < count; i++) {
      let u = start + i,
        v = start + ((i + 1) % count);
      cell(u, v, u + count, v + count);
      triangle(b, v, u);
      triangle(t, u + count, v + count);
    }
  };
  for (let i = 0; i < rubble; i++) {
    let side = R() < 0.5 ? -1 : 1;
    let y = R() * 0.944 - 0.61,
      x = at(side < 0 ? lm : rm, y) + side * (0.012 + R() * 0.073);
    if (i < 42) {
      x = side * R() * 0.63;
      y = -0.68 + Math.abs(x) * 0.438 - 0.09 * R();
    }
    let z = R() * 0.4 - 0.148;
    const flank = i >= 42 && i % 11 === 0;
    let scale = flank ? 0.027 + 0.023 * R()
      : i < 18 ? 0.018 + 0.028 * R() : 0.003 + pow(R(), 3) * 0.026;
    let dir = side * (0.043 + 0.138 * R()),
      up = 0.085 + pow(R(), 1.5) * 0.327;
    addShard(
      [x, y, z],
      scale,
      0.89 + 1.64 * R(),
      side * (0.09 + R() * 0.91),
      [dir, up, 0.44 * R() - 0.12],
      R(),
      3,
      side,
    );
  }
  for (let i = 0; i < splinters; i++) {
    const side = R() > 0.5 ? 1 : -1,
      y = R() * 1.01 - 0.56;
    const x = fault(y) + side * (0.01 + R() * 0.11);
    addShard(
      [x, y, 0.124 + 0.143 * R()],
      0.003 + pow(R(), 2) * 0.018,
      1.5 + 1.75 * R(),
      side * R(),
      [side * (0.143 + 0.67 * R()), (R() - 0.32) * 0.814, 0.29 + R() * 0.66],
      R(),
      4,
      side,
    );
  }
  // Independent polyhedra on a tilted orbit. Preserve the original
  // geological seed sequence so the contour and contact points stay put.
  for (let i = 0; i < satellites; ++i) {
    const phase = (i + 0.52 * R()) / satellites;
    const size = i % 5 === 0 ? 0.063 : 0.012 + 0.029 * R();
    addShard([0, 0, 0], size, 1.45 + R(), -1.22, [phase, R(), R()], R(), 5, i % 2 ? 1 : -1);
  }
  // Average geometric normals on the large crags only. Fragments retain
  // sharp silhouettes, including the facets around the fracture.
  const normals = new Float32Array(vertexCount * 3);
  for (let j = 0; j < indexCount; j += 3) {
    const a = idx[j] * 15,
      b = idx[j + 1] * 15,
      c = idx[j + 2] * 15;
    // The inner cliff of the first peak precedes the second peak's front.
    if (verts[a + 6] !== 0) continue;
    const x = verts[b] - verts[a],
      y = verts[b + 1] - verts[a + 1],
      z = verts[b + 2] - verts[a + 2];
    const u = verts[c] - verts[a],
      v = verts[c + 1] - verts[a + 1],
      w = verts[c + 2] - verts[a + 2];
    const d = verts[a + 5];
    for (let k = j; k < j + 3; k++) {
      let o = idx[k] * 3;
      normals[o] += (y * w - z * v) * d;
      normals[o + 1] += (z * u - x * w) * d;
      normals[o + 2] += (x * v - y * u) * d;
    }
  }
  for (let j = 0; j < normals.length; j += 3) {
    let n = Math.max(1e-9, Math.hypot(normals[j], normals[j + 1], normals[j + 2]));
    normals[j] /= n;
    normals[j + 1] /= n;
    normals[j + 2] /= n;
  }
  return {
    vertices: verts.subarray(0, vertexCount * 15),
    normals,
    indices: idx.subarray(0, indexCount),
    noise,
  };
}

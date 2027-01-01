// Non-musical foley. Short contact noise, a damped body transient and stone
// chips. Only an explicit click can create or enable the audio context.
function impactSound() {
  let ctx,
    master,
    switchOn = false;
  const library = [];
  function makeClip(i) {
    const heavy = i === 6,
      rand = randomFrom(3911 + i * 17681),
      hz = ctx.sampleRate;
    const buf = ctx.createBuffer(1, Math.ceil((heavy ? 0.832 : 0.148) * hz), hz);
    const out = buf.getChannelData(0);
    let low = 0,
      high = 0,
      prev = 0,
      slow = 0;
    const rate = 0.91 + rand() * 0.15;
    for (let j = 0; j < out.length; j++) {
      const t = (j / hz) * rate,
        s = rand() * 2 - 1;
      const pop = s - prev;
      prev = s;
      low += (s - low) * 0.138;
      high += (s - high) * 0.53;
      slow += (s - slow) * 0.026;
      const start = sat(j / 22);
      if (!heavy) {
        const contact = (high * 0.57 + pop * 0.16) * exp(-t * 313) + low * 0.35 * exp(-t * 57);
        const knock = 0.31 * sin(TAU * (98 * t + 0.827 * (1 - exp(-81 * t)))) * exp(-t * 52);
        const tick = 0.145 * sin(TAU * (287 + rate * 71) * t) * exp(-t * 125);
        const grit = t > 0.018 ? (high - low) * 0.16 * exp(-(t - 0.018) * 174) : 0;
        out[j] = start * 0.59 * Math.tanh(contact + knock + tick + grit);
      } else {
        const crack = (high * 0.51 + pop * 0.128) * exp(-86 * t);
        const impact = (low * 0.83 + 0.48 * slow) * exp(-7 * t);
        const weight = 0.49 * sin(TAU * (45 * t + 1.56 * (1 - exp(-37 * t)))) * exp(-10 * t);
        out[j] = start * 0.62 * Math.tanh(crack + impact + weight + slow * 0.64 * exp(-4 * t));
      }
    }
    for (let k = 0; k < (heavy ? 18 : 4); k++) {
      let j0 = Math.floor((heavy ? 0.039 + 0.5 * rand() : 0.008 + 0.052 * rand()) * hz);
      const strength = (0.03 + rand() * 0.082) * (1 - j0 / out.length);
      let filtered = 0;
      for (let j = j0; j < Math.min(out.length, j0 + hz * 0.034); j++) {
        filtered += (rand() * 2 - 1 - filtered) * 0.4;
        out[j] += strength * filtered * exp((-(j - j0) * 170) / hz);
      }
    }
    return buf;
  }
  async function toggle() {
    if (!ctx) {
      ctx = new AudioContext({ latencyHint: "interactive" });
      master = ctx.createGain();
      master.gain.value = 0;
      master.connect(ctx.destination);
      for (let i = 0; i < 7; i++) library.push(makeClip(i));
    }
    const enabled = !switchOn;
    if (enabled && ctx.state !== "running") await ctx.resume();
    switchOn = enabled;
    master.gain.setTargetAtTime(switchOn ? 0.74 : 0, ctx.currentTime, 0.006);
    return switchOn;
  }
  function sound(i, weight = false) {
    if (!switchOn || document.hidden || ctx.state !== "running") return;
    const source = ctx.createBufferSource();
    source.buffer = library[weight ? 6 : i % 6];
    source.connect(master);
    source.start();
    source.onended = () => source.disconnect();
  }
  return { toggle, sound };
}

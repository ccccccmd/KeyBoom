const $ = (s) => document.getElementById(s);
const labels = $("labels").dataset;
function startStudy() {
  const canvas = $("art"),
    seek = $("seek"),
    watch = $("watch");
  const embedded = window.parent !== window;
  document.body.classList.toggle("embedded", embedded);
  const audio = impactSound();
  let gpu;
  function fallback() {
    gpu = null;
    canvas.hidden = true;
    $("still").hidden = false;
    document.body.classList.add("flat");
  }
  try {
    gpu = peakRenderer(canvas);
  } catch {
    fallback();
  }
  const reduce = matchMedia("(prefers-reduced-motion: reduce)");
  const bars = Array.from({ length: NEEDED }, () => {
    const b = document.createElement("span");
    $("bars").appendChild(b);
    return b;
  });
  const startIcon =
    '<svg class="icon" viewBox="0 0 24 24"><path d="M6 3L21 12L6 21Z" fill="currentColor"/></svg>';
  const pauseIcon =
    '<svg class="icon" viewBox="0 0 24 24"><path d="M7 5v14M17 5v14" style="stroke-width:5"/></svg>';
  const text = labels.prose;
  let compact = false,
    auto = true,
    running = false,
    active = false;
  let clock = 0,
    last = performance.now(),
    frame = 0;
  let taps = rhythm(),
    prior = clock,
    resetAfter = 0;
  let prevControls = "",
    prevValue = -1,
    lastLabel = "",
    lastProgress = -1;
  let width = 0,
    height = 0,
    sampling = 1;
  function sizing() {
    const bounds = (gpu ? canvas : $("still")).getBoundingClientRect();
    if (!bounds.width || !bounds.height) return;
    const dpi = compact ? Math.min(2, devicePixelRatio + 1) : Math.min(1.4, devicePixelRatio);
    const factor = Math.min(
      dpi,
      (compact ? 480 : 1536) / bounds.width,
      (compact ? 360 : 940) / bounds.height,
    );
    width = Math.max(4, Math.round(bounds.width * factor));
    height = Math.max(4, Math.round(bounds.height * factor));
    sampling = compact ? 1 : 1.05;
    $("measure").textContent = Math.round(bounds.width) + " × " + Math.round(bounds.height) + " px";
  }
  function controls(s) {
    const label = auto && running ? labels.pause : auto && clock > 0 && clock < LOOP - 0.001 ? labels.resume : labels.play;
    $("hint").hidden = running || active || s.q > 0.001;
    if (prevControls !== label) {
      watch.innerHTML = (running && auto ? pauseIcon : startIcon) + label;
      watch.setAttribute("aria-label", label);
      prevControls = label;
    }
    const energy = charge(s);
    const energyColor =
      s.snap >= 0 && s.n === NEEDED ? "#fd632d" : s.q > 0.68 ? "#ffb141" : s.q > 0.43 ? "#cef2ff" : "#62baff";
    const state = energy + "-" + energyColor;
    if (lastLabel !== state) {
      $("count").innerHTML = String(energy).padStart(2, "0") + " <span>/ " + NEEDED + "</span>";
      lastLabel = state;
      bars.forEach((b, i) => (b.style.background = i < energy ? energyColor : ""));
    }
    if (prevValue !== s.n) {
      $("prose").textContent = text.slice(0, Math.min(s.n, NEEDED));
      prevValue = s.n;
    }
    const progress = auto ? clock : (energy / NEEDED) * LOOP;
    if (lastProgress !== progress) {
      seek.value = String(progress);
      seek.style.setProperty("--linepos", (100 * progress) / LOOP + "%");
      lastProgress = progress;
    }
    const time = auto ? clock.toFixed(1) + " s" : labels.live;
    if ($("time").textContent !== time) $("time").textContent = time;
    const tip = auto ? labels.try : labels.type;
    if ($("tip").textContent !== tip) $("tip").textContent = tip;
  }
  function render() {
    const seq = auto ? beats : taps;
    const s = dynamics(clock, seq);
    if (auto && running) {
      for (let i = 0; i < seq.length; i++) if (seq[i] > prior && seq[i] <= clock) audio.sound(i);
    }
    const release = s.full + RELEASE_DELAY;
    if ((active || running) && prior < release && release <= clock) audio.sound(0, true);
    if (!gpu) {
      $("fissure").setAttribute("stroke", s.q > 0.62 ? "#ff9b3b" : "#37acff");
      $("fissure").setAttribute("stroke-dasharray", s.q + " 1");
      const shade = smooth(0.12, 1, s.q);
      $("eclipse").setAttribute("cx", 351 + 59 * (1 - shade));
      $("eclipse").setAttribute("cy", 69 - 32 * (1 - shade));
      $("rim").setAttribute("opacity", shade * shade);
    } else {
      // Preserve the charge and colour without recoil, flashes, flight
      // or camera movement when the visitor prefers less motion.
      const scene = reduce.matches ? { ...dynamics(0, []), q: s.q, calm: true } : s;
      gpu.render(scene, width, height, compact, sampling);
    }
    controls(s);
    prior = clock;
  }
  function update(now) {
    if (running || active) clock += Math.max(0, now - last) * 0.001;
    if (auto && clock >= LOOP) {
      clock = LOOP;
      running = false;
    }
    if (!auto && clock >= resetAfter) active = false;
    last = now;
  }
  function request() {
    if (!frame && !document.hidden) frame = requestAnimationFrame(tick);
  }
  function tick() {
    frame = 0;
    const now = performance.now();
    if (!document.hidden) {
      update(now);
      render();
      if (running || active) request();
    }
  }
  function play(replay) {
    if (replay || !auto || clock >= LOOP - 0.001) {
      auto = true;
      clock = 0;
      running = true;
      active = false;
      taps = rhythm();
      seek.disabled = false;
    } else running = !running;
    last = performance.now();
    prior = clock;
    request();
  }
  function hit() {
    if (document.hidden) return;
    const now = performance.now();
    update(now);
    if (auto) {
      taps = rhythmAt(clock, beats);
      auto = false;
      running = false;
      seek.disabled = true;
    }
    strikePeak(taps, clock);
    resetAfter = Math.max(
      Math.max(taps.full, taps.queued) + SHOT,
      clock + (taps.count ? DECAY_END : HIT_TAIL),
    );
    audio.sound(taps.contacts.at(-1).id - 1);
    active = true;
    last = now;
    // Render on the down edge instead of waiting for key-up or a timer.
    render();
    request();
  }
  function view(small) {
    document.body.classList.toggle("corner", (compact = small));
    $("small").setAttribute("aria-pressed", String(small));
    $("big").setAttribute("aria-pressed", String(!small));
    sizing();
    request();
  }
  $("small").onclick = () => view(true);
  $("big").onclick = () => view(false);
  $("paper").onclick = () => {
    $("paper").textContent = document.body.classList.toggle("night") ? labels.light : labels.dark;
  };
  $("position").onchange = (e) => {
    document.body.dataset.pos = e.target.value;
    e.target.blur();
  };
  $("sound").onclick = async () => {
    try {
      const on = await audio.toggle();
      $("sound").setAttribute("aria-pressed", String(on));
      $("sound").title = on ? labels.mute : labels.enable;
      $("sound").setAttribute("aria-label", $("sound").title);
    } catch {
      $("sound").title = labels.unavailable;
    }
  };
  $("again").onclick = () => play(true);
  watch.onclick = () => play(false);
  seek.oninput = () => {
    auto = true;
    active = false;
    running = false;
    clock = prior = Number(seek.value);
    request();
  };
  $("stage").addEventListener("pointerdown", (e) => {
    if (e.isPrimary && e.button === 0) hit();
  });
  $("strike").addEventListener("pointerdown", (e) => {
    if (e.isPrimary && e.button === 0) hit();
  });
  $("strike").addEventListener("click", (e) => {
    if (e.detail === 0) hit();
  });
  document.addEventListener("pointerup", (e) => {
    const ctrl = e.target.closest("button");
    if (ctrl) ctrl.blur();
  });
  // Only the timing of a local key-down drives the animation. Do not
  // store pressed characters or echo them into the simulated document.
  window.addEventListener("keydown", (e) => {
    if (
      e.ctrlKey ||
      e.altKey ||
      e.metaKey ||
      !document.hasFocus() ||
      e.target instanceof HTMLSelectElement
    )
      return;
    if (e.key === "Escape") {
      if (embedded) window.parent.postMessage("peak:exit", "*");
      else {
        running = false;
        active = false;
        request();
      }
      return;
    }
    if (
      e.target instanceof HTMLButtonElement &&
      (e.key === " " || e.key === "Enter") &&
      e.target !== $("strike")
    )
      return;
    if (
      e.key.length === 1 ||
      e.isComposing ||
      e.key === "Enter" ||
      e.key === "Backspace" ||
      e.key === "Process"
    ) {
      e.preventDefault();
      if (!e.repeat) hit();
    }
  });
  document.addEventListener("visibilitychange", () => {
    if (document.hidden) {
      if (frame) cancelAnimationFrame(frame);
      frame = 0;
    } else {
      last = performance.now();
      request();
    }
  });
  function setHint() {
    $("goal").textContent = gpu && !reduce.matches ? labels.goal : labels.simple;
  }
  canvas.addEventListener("webglcontextlost", () => {
    fallback();
    setHint();
    request();
  });
  reduce.addEventListener("change", () => {
    setHint();
    request();
  });
  window.addEventListener("resize", () => {
    sizing();
    request();
  });
  if (location.hash === "#corner") {
    const pos = new URLSearchParams(location.search).get("pos");
    if (["tl", "tr", "bl", "br"].includes(pos)) {
      document.body.dataset.pos = pos;
      $("position").value = pos;
    }
    view(true);
  }
  setHint();
  sizing();
  render();
  $("loading").hidden = true;
  last = performance.now();
}
requestAnimationFrame(() =>
  requestAnimationFrame(() => {
    try {
      startStudy();
    } catch (error) {
      console.error(error);
      $("loading").textContent = labels.error;
    }
  }),
);

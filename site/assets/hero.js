// The cover is a rendered still. The first interaction starts the same bounded
// contact / burst clock used to bake the desktop atlas. No idle render loop.
(() => {
  const assets = new URL("./", document.currentScript.src);
  const hero = document.querySelector(".hero");
  const peak = document.getElementById("mountain");
  const button = document.getElementById("strike");
  const demo = document.getElementById("demo");
  const dialog = document.getElementById("peak-dialog");
  const meter = hero.querySelector(".meter");
  const value = meter.querySelector("b");
  const reduced = matchMedia("(prefers-reduced-motion: reduce)");
  let canvas = peak.querySelector("canvas");
  const cover = peak.querySelector("picture");
  const still = peak.querySelector(".still");
  const bars = Array.from({length: NEEDED}, () => {
    const tick = document.createElement("i");
    meter.querySelector(".ticks").append(tick);
    return tick;
  });
  let worker, ready = false, busy = false, failed = false, serial = 0;
  let auto = false, taps = rhythm(), origin = 0, frame = 0, timer = 0, release = 0;
  let onscreen = true;
  const seconds = () => performance.now() / 1000;
  function active() {
    return onscreen && !document.hidden && !dialog.open;
  }
  function display(n) {
    if (Number(meter.getAttribute("aria-valuenow")) === n) return;
    if (n === NEEDED && !hero.classList.contains("played")) {
      const label = document.querySelector("#try-peak span");
      label.textContent = label.dataset.reveal;
      hero.classList.add("played");
    }
    value.textContent = String(n).padStart(2, "0");
    meter.setAttribute("aria-valuenow", n);
    bars.forEach((bar, i) => bar.classList.toggle("lit", i < n));
    meter.dataset.heat = n > 10 ? "gold" : n ? "ice" : "off";
  }
  function setDemo(on) {
    auto = on;
    demo.setAttribute("aria-pressed", String(on));
    demo.querySelector("span").textContent = on ? demo.dataset.stop : demo.dataset.play;
  }
  function cancel() {
    clearTimeout(timer);
    cancelAnimationFrame(frame);
    frame = 0;
  }
  function reset() {
    cancel();
    if (auto) setDemo(false);
    taps = rhythm();
    display(0);
    cover.hidden = false;
    still.hidden = canvas.hidden = true;
    serial++;
    if (worker) {
      clearTimeout(release);
      release = setTimeout(dispose, 15000);
    }
  }
  function request() {
    if (!frame && active()) frame = requestAnimationFrame(draw);
  }
  function dispose() {
    if (!worker) return;
    worker.terminate();
    worker = null;
    ready = busy = false;
    // A canvas handed to an OffscreenCanvas cannot be transferred twice.
    const fresh = canvas.cloneNode(false);
    fresh.hidden = true;
    canvas.replaceWith(fresh);
    canvas = fresh;
  }
  function fallback() {
    failed = true;
    dispose();
    request();
  }
  function start() {
    if (worker || failed || reduced.matches) return;
    try {
      const url = URL.createObjectURL(new Blob([peakWorkerSource], {type:"text/javascript"}));
      try { worker = new Worker(url); }
      finally { URL.revokeObjectURL(url); }
      const offscreen = canvas.transferControlToOffscreen();
      worker.onerror = fallback;
      worker.onmessage = ({data}) => {
        if (data === "fallback") return fallback();
        if (data === "ready") {
          ready = true;
          clearTimeout(timer);
          request();
        } else {
          busy = false;
          if (data === serial && active() && (auto || taps.last !== -Infinity)) {
            cover.hidden = still.hidden = true;
            canvas.hidden = false;
          }
        }
      };
      worker.postMessage({canvas: offscreen}, [offscreen]);
    } catch { fallback(); }
  }
  function sample(s) {
    if (ready && !busy) {
      const scale = Math.min(devicePixelRatio || 1, 1.5);
      const width = Math.min(1024, Math.max(4, Math.round(peak.clientWidth * scale / 4) * 4));
      busy = true;
      worker.postMessage({scene:s, width, serial});
    }
    if (!canvas.hidden || reduced.matches || s.n === 0) return;
    const file = s.n === NEEDED ? "split" : s.n <= 5 ? "spark" : s.n <= 10 ? "fault" : "charged";
    if (file && file !== still.dataset.file) {
      still.dataset.file = file;
      still.src = new URL(file + ".webp", assets).href;
    }
    still.hidden = !file;
    cover.hidden = !!file;
  }
  function draw() {
    frame = 0;
    if (!active()) return;
    const t = seconds() - origin;
    const s = dynamics(t, auto ? beats : taps);
    if (auto ? t >= beats.at(-1) + SHOT : !s.n) return reset();
    if (auto && t < beats[0]) {
      timer = setTimeout(request, (beats[0] - t) * 1000);
      return;
    }
    display(charge(s));
    sample(s);
    if (!auto && !s.hits.length && t >= s.full + SHOT && t < taps.last + DECAY_START) {
      timer = setTimeout(request, (taps.last + DECAY_START - t) * 1000);
    } else if (!ready) {
      timer = setTimeout(request, 50);
    } else request();
  }
  function hit() {
    if (!active()) return;
    const now = seconds();
    if (auto) reset();
    clearTimeout(release);
    clearTimeout(timer);
    if (taps.last === -Infinity) origin = now;
    strikePeak(taps, now - origin);
    display(taps.count || NEEDED);
    start();
    if (!reduced.matches && button.animate) {
      if ((!ready || canvas.hidden) && taps.count < 6) {
        const point = peak.querySelector(".contact");
        point.getAnimations().forEach(animation => animation.cancel());
        point.animate([{opacity:1, transform:"translate(-50%,-50%) scale(1.3)"},
          {opacity:0, transform:"translate(-50%,-50%) scale(.65)"}], {duration:190});
      }
      button.getAnimations().forEach(animation => animation.cancel());
      button.animate([{transform:"translateY(2px)", boxShadow:"0 1px 0 #938877"},
        {transform:"none", boxShadow:"0 3px 0 #938877"}], {duration:120, easing:"ease-out"});
    }
    request();
  }

  document.querySelector(".skip").addEventListener("click", event => {
    event.preventDefault();
    window.scrollTo({top:0,behavior:"instant"});
    peak.focus({preventScroll:true});
  });
  demo.addEventListener("click", () => {
    const starting = !auto;
    reset();
    if (starting) {
      clearTimeout(release);
      origin = seconds();
      setDemo(true);
      start();
      request();
    }
  });
  for (const target of [button, peak]) {
    target.addEventListener("pointerdown", event => {
      if (event.button === 0 && event.isPrimary) hit();
    });
    target.addEventListener("click", event => {
      if (event.detail === 0) hit();
    });
  }
  // Leave browser shortcuts, navigation keys and focused page controls alone.
  window.addEventListener("keydown", event => {
    if (!active() || document.querySelector("nav.open") || event.defaultPrevented || event.repeat || event.ctrlKey || event.altKey ||
        event.metaKey || event.target.isContentEditable ||
        event.target.closest("input,select,textarea,[role=textbox]")) return;
    const control = event.target.closest("button,a");
    if (control && control !== button && control !== peak &&
        (event.key === "Enter" || event.key === " ")) return;
    if (event.key.length !== 1 && event.key !== "Enter" && event.key !== "Backspace" &&
        event.key !== "Process" && !event.isComposing) return;
    if (!event.isComposing && [" ", "Enter", "Backspace"].includes(event.key)) event.preventDefault();
    hit();
  });
  new IntersectionObserver(([entry]) => {
    onscreen = entry.intersectionRatio >= 0.35;
    if (!onscreen) reset();
  }, {threshold: 0.35}).observe(peak);
  document.addEventListener("visibilitychange", () => { if (document.hidden) reset(); });
  document.addEventListener("peak:suspend", reset);
  function unload() {
    reset();
    clearTimeout(release);
    dispose();
  }
  reduced.addEventListener("change", unload);
  window.addEventListener("pagehide", unload);
})();

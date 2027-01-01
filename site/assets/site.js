(() => {
  const assets = new URL("./", document.currentScript.src);
  const byId = id => document.getElementById(id);
  const buttons = Array.from(document.querySelectorAll("button[data-theme]"));
  const panel = byId("preview");
  const reel = byId("reel");
  const loop = byId("loop");
  const unavailable = byId("unavailable");
  const dialog = byId("peak-dialog");
  const motion = window.matchMedia("(prefers-reduced-motion: reduce)");
  const language = document.querySelector(".language");
  const other = language.href;
  const parameters = new URL(location.href).searchParams;
  const menu = document.querySelector(".menu");
  const navigation = byId("navigation");
  const choices = Array.from(document.querySelectorAll("button[data-corner]"));
  const paper = document.querySelector(".paper");
  const trialLinks = [byId("try-peak"), byId("open-paper"), byId("paper-preview")].filter(Boolean);
  let selected = "storm";
  let pos = "tr";
  let visible = false;
  let manual = ["0", "1"].includes(parameters.get("loop"));

  function settings(url) {
    if (selected === "storm") url.searchParams.delete("effect");
    else url.searchParams.set("effect", selected);
    if (pos === "tr") url.searchParams.delete("pos");
    else url.searchParams.set("pos", pos);
    if (manual) url.searchParams.set("loop", loop.checked ? "1" : "0");
    else url.searchParams.delete("loop");
    return url;
  }
  function translation() {
    const link = settings(new URL(other));
    if (["#corner", "#effects", "#guide", "#privacy", "#mountain", "#top"].includes(location.hash))
      link.hash = location.hash;
    language.href = link.href;
  }
  function remember() {
    if (location.protocol !== "file:")
      history.replaceState(null, "", settings(new URL(location.href)));
    translation();
  }
  function showEffect() {
    const animate = visible && loop.checked && !document.hidden && !dialog?.open && unavailable.hidden;
    const source = new URL(animate ? selected + ".gif" : "poster-" + selected + ".png", assets).href;
    if (reel.src !== source) reel.src = source;
  }
  function retry() {
    unavailable.hidden = true;
    showEffect();
  }
  reel.addEventListener("error", () => {
    if (!reel.src.endsWith("/" + selected + ".gif")) return;
    unavailable.hidden = false;
    showEffect();
  });
  byId("retry").addEventListener("click", retry);
  loop.checked = manual ? parameters.get("loop") === "1" : !motion.matches;
  loop.addEventListener("change", () => {
    manual = true;
    retry();
    remember();
  });
  motion.addEventListener("change", () => {
    manual = false;
    loop.checked = !motion.matches;
    remember();
    showEffect();
  });
  new IntersectionObserver(([entry]) => {
    visible = entry.isIntersecting;
    showEffect();
  }).observe(reel);
  document.addEventListener("visibilitychange", showEffect);

  function select(button) {
    const name = button.dataset.theme;
    if (name === selected) return;
    selected = name;
    for (const item of buttons) item.setAttribute("aria-pressed", String(item === button));
    byId("reel-description").textContent = button.dataset.caption;
    byId("how").textContent = button.dataset.how;
    const src = suffix => new URL(suffix, assets).href;
    panel.srcset = src("panel-" + name + "-mobile.webp") + " 720w, " + src("panel-" + name + ".webp") + " 1440w";
    panel.src = src("panel-" + name + ".webp");
    panel.alt = button.dataset.panel;
    reel.alt = button.dataset.animation;
    retry();
  }
  for (const item of buttons) {
    item.addEventListener("click", () => { select(item); remember(); });
    if (item.dataset.theme === parameters.get("effect")) select(item);
  }
  showEffect();
  function chooseCorner(button) {
    pos = button.dataset.corner;
    paper.dataset.pos = pos;
    for (const item of choices) item.setAttribute("aria-pressed", String(item === button));
    byId("current-corner").textContent = button.getAttribute("aria-label");
    for (const a of trialLinks) {
      const href = new URL(a.href);
      href.searchParams.set("pos", pos);
      a.href = href.href;
    }
  }
  for (const item of choices) {
    item.addEventListener("click", () => { chooseCorner(item); remember(); });
    if (item.dataset.corner === parameters.get("pos")) chooseCorner(item);
  }
  translation();
  window.addEventListener("hashchange", translation);

  function setMenu(open) {
    menu.setAttribute("aria-expanded", String(open));
    navigation.classList.toggle("open", open);
  }
  if (menu && navigation) {
    menu.addEventListener("click", () => {
      const open = !navigation.classList.contains("open");
      setMenu(open);
      if (open) navigation.querySelector("a").focus({preventScroll:true});
    });
    document.addEventListener("click", event => {
      if (!menu.contains(event.target)) setMenu(false);
    });
    document.addEventListener("focusin", event => {
      if (!navigation.contains(event.target) && !menu.contains(event.target)) setMenu(false);
    });
    window.addEventListener("keydown", event => {
      if (event.key === "Escape" && navigation.classList.contains("open")) {
        setMenu(false);
        menu.focus();
      }
    });
    window.matchMedia("(min-width: 801px)").addEventListener("change", () => setMenu(false));
  }

  if (!dialog?.showModal) return;
  let frame, opener;
  for (const entry of trialLinks) entry.addEventListener("click", event => {
    if (event.ctrlKey || event.metaKey || event.shiftKey || event.altKey) return;
    event.preventDefault();
    if (dialog.open || frame) return;
    const trial = document.createElement("iframe");
    trial.title = dialog.getAttribute("aria-label");
    if (location.protocol !== "file:") trial.setAttribute("sandbox", "allow-scripts");
    trial.referrerPolicy = "no-referrer";
    trial.src = entry.href;
    trial.addEventListener("load", () => {
      if (dialog.open && frame === trial) trial.focus();
    }, { once: true });
    frame = trial;
    opener = entry;
    dialog.showModal();
    showEffect();
    document.dispatchEvent(new Event("peak:suspend"));
    dialog.appendChild(trial);
  });
  dialog.querySelector("button").addEventListener("click", () => dialog.close());
  window.addEventListener("message", event => {
    if (dialog.open && frame && event.source === frame.contentWindow && event.data === "peak:exit")
      dialog.close();
  });
  dialog.addEventListener("close", () => {
    frame?.remove();
    frame = null;
    showEffect();
    opener.focus({ preventScroll: true });
  });
})();

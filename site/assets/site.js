(() => {
  const themes = { storm: "雷霆熔金", blade: "次元剑气" };
  const art = document.getElementById("landscape");
  const panel = document.getElementById("preview");
  const video = document.getElementById("reel");
  const file = document.getElementById("video-file");
  const buttons = document.querySelectorAll("button[data-theme]");
  let current = "storm";

  function select(theme) {
    if (theme === current || !Object.hasOwn(themes, theme)) return;
    current = theme;
    for (const item of buttons) {
      item.setAttribute("aria-pressed", String(item.dataset.theme === theme));
    }
    const name = themes[theme];
    document.getElementById("compact").srcset = "assets/" + theme + "-mobile.jpg";
    art.src = "assets/" + theme + ".jpg";
    panel.srcset = "assets/panel-" + theme + "-mobile.webp 720w, assets/panel-" + theme + ".webp 1440w";
    panel.src = "assets/panel-" + theme + ".webp";
    panel.alt = "KeyBoom 桌面主窗口，" + name + "主题，全局特效默认关闭";
    video.pause();
    video.poster = "assets/poster-" + theme + ".png";
    video.src = file.href = "assets/" + theme + ".mp4";
    video.setAttribute("aria-label", name + "，无声特效演示");
    video.load();
  }

  for (const item of buttons) {
    item.addEventListener("click", () => select(item.dataset.theme));
  }
  document.addEventListener("visibilitychange", () => {
    if (document.hidden) video.pause();
  });
})();

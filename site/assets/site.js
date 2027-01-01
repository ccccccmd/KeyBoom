// The two pages share one clip. Keep a still first frame on screen until
// playback is allowed, and release the animation when the hero is offscreen.
(() => {
  const reel = document.getElementById('reel');
  const loop = document.getElementById('loop');
  const error = document.getElementById('unavailable');
  const music = document.getElementById('music');
  const audio = document.getElementById('rhythm');
  const musicError = document.getElementById('music-error');
  const language = document.querySelector('.language');
  const poster = reel.src;
  const animation = new URL(reel.dataset.animation, document.baseURI).href;
  const motion = matchMedia('(prefers-reduced-motion: reduce)');
  const page = new URL(location.href);
  const other = new URL(language.href);
  let manual = ['0', '1'].includes(page.searchParams.get('loop'));
  let visible = false;

  function syncLinks() {
    other.hash = ['#guide', '#privacy', '#top'].includes(location.hash) ? location.hash : '';
    if (manual) other.searchParams.set('loop', loop.checked ? '1' : '0');
    else other.searchParams.delete('loop');
    language.href = other.href;
  }
  // Native playback only. The eight-second score spans four two-second
  // loops. Restart the cached image on play and at each audio wrap, not
  // on a JS timer that could drift or keep running in the background.
  let attempt = 0, alignment = 0;
  function silence() {
    attempt++;
    clearTimeout(alignment);
    audio.pause();
    music.setAttribute('aria-pressed', 'false');
    musicError.hidden = true;
  }
  function align() {
    // "playing" can precede actual clock advancement, even for local files.
    // Only check during startup, then let both native decoders run freely.
    clearTimeout(alignment);
    const deadline = performance.now() + 1000;
    function onFirstSample() {
      if (audio.paused || music.disabled) return;
      if (audio.currentTime === 0 && performance.now() < deadline) {
        alignment = setTimeout(onFirstSample, 8);
      } else if (audio.currentTime < 0.12) {
        reel.src = animation;
      }
    }
    onFirstSample();
  }
  audio.addEventListener('playing', align);
  audio.addEventListener('seeked', align);
  function failed() {
    silence();
    musicError.hidden = false;
  }
  audio.addEventListener('error', () => {
    if (music.getAttribute('aria-pressed') === 'true') failed();
  });
  music.addEventListener('click', async () => {
    if (music.disabled) return;
    if (music.getAttribute('aria-pressed') === 'true') return silence();
    const current = ++attempt;
    music.setAttribute('aria-pressed', 'true');
    musicError.hidden = true;
    try {
      if (!audio.src || audio.error) audio.src = audio.dataset.src;
      else audio.currentTime = 0;
      await audio.play();
    } catch {
      if (attempt === current) failed();
    }
  });
  window.addEventListener('pagehide', silence);
  function refresh() {
    const playing = visible && !document.hidden && loop.checked && error.hidden;
    const src = playing ? animation : poster;
    if (reel.src !== src) reel.src = src;
    music.disabled = !playing || !reel.complete || !reel.naturalWidth;
    music.title = playing ? music.dataset.title : music.dataset.idle;
    if (!playing) silence();
  }
  function preference() {
    loop.checked = manual ? page.searchParams.get('loop') === '1'
      : !motion.matches && !navigator.connection?.saveData;
    syncLinks();
    refresh();
  }

  reel.addEventListener('load', refresh);
  reel.addEventListener('error', () => {
    if (reel.src !== animation) return;
    error.hidden = false;
    refresh();
  });
  document.getElementById('retry').addEventListener('click', () => {
    error.hidden = true;
    refresh();
  });
  loop.addEventListener('change', () => {
    manual = true;
    page.searchParams.set('loop', loop.checked ? '1' : '0');
    if (location.protocol !== 'file:') {
      page.hash = location.hash;
      history.replaceState(null, '', page);
    }
    error.hidden = true;
    syncLinks();
    refresh();
  });
  motion.addEventListener('change', () => {
    manual = false;
    preference();
  });
  document.addEventListener('visibilitychange', refresh);
  window.addEventListener('hashchange', syncLinks);
  preference();
  loop.closest('label').hidden = false;
  music.hidden = false;
  new IntersectionObserver(([entry]) => {
    visible = entry.isIntersecting;
    refresh();
  }).observe(reel);
})();

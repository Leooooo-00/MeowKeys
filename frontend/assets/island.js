/* Lucian UX/UI Prompt #459 · MIT License (c) 2026 Seokwoooo · https://lucianlabs.dev/uxui-prompt/#459 */
import { isTauri, invokeCmd, listenEvt, emitEvt, putBounded } from './shared.js';

const TODO_STORAGE_KEY = 'meowkeys-todos-v1';
const ACT = ['music', 'timer', 'stopwatch', 'todo'];
const SIZE = {
  c: [206, 36, 18],
  me: [316, 160, 40],
  te: [316, 84, 42],
  se: [316, 156, 38],
  de: [316, 84, 42],
  al: [328, 84, 42],
};

const root = document.querySelector('.u459');
const q = (s) => root.querySelector(s);
const qa = (s) => [].slice.call(root.querySelectorAll(s));

const at = q('.u459-at');
const isl = q('.u459-i');
const tap = q('.u459-tap');
const subPill = q('#isl-sub');
const live = q('.u459-live');
const layers = qa('.u459-v');
const ring = q('.u459-ring .fg');
const bar = q('.u459-bar i');
const rm = window.matchMedia('(prefers-reduced-motion: reduce)').matches;

let act = 0;
let ex = false;
let collapseTimer = 0;
let activeAlert = null;
let alertTimer = 0;
let tempDismissTimer = 0;
let isTempIsland = false;

let music = {
  running: false,
  title: '',
  artist: '',
  coverDataUrl: null,
  isPlaying: false,
  canSeek: false,
  positionMs: 0,
  durationMs: 0,
};
let posAnchorMs = 0;
let posAnchorAt = performance.now();
const coverByKey = new Map();
let currentTrackKey = '';
let lastRenderedCover = undefined;

let pomo = {
  running: false,
  mode: 'work',
  remainingSec: 25 * 60,
  totalSec: 25 * 60,
};

let stopwatch = {
  mode: 'countdown',
  running: false,
  elapsedMs: 0,
  elapsedSec: 0,
  countdownTotalSec: 15 * 60,
  countdownRemainingSec: 15 * 60,
  laps: [],
};
let swAnchorMs = 0;
let swAnchorAt = performance.now();

function getLiveStopwatchMs() {
  if (!stopwatch.running || stopwatch.mode !== 'stopwatch') {
    return swAnchorMs;
  }
  return swAnchorMs + Math.max(0, performance.now() - swAnchorAt);
}

const TICK_STEP = 10;
const MAX_MIN = 60;
const rulerEl = q('#isl-ruler');
const rulerTrack = q('#isl-ruler-track');
let rulerMin = 15;

let lastWheelSwitchAt = 0;
let lastSubType = '';

let todos = loadTodos();

function loadTodos() {
  try {
    const raw = localStorage.getItem(TODO_STORAGE_KEY);
    if (raw) {
      const parsed = JSON.parse(raw);
      if (Array.isArray(parsed)) return parsed;
    }
  } catch {
    // ignore
  }
  return [];
}

function saveTodos() {
  try {
    localStorage.setItem(TODO_STORAGE_KEY, JSON.stringify(todos));
  } catch {
    // ignore
  }
}

function fmtSec(sec) {
  const s = Math.max(0, Math.floor(sec));
  const m = Math.floor(s / 60);
  const r = s % 60;
  return `${m}:${String(r).padStart(2, '0')}`;
}

function fmtHmsCs(ms) {
  const totalCs = Math.max(0, Math.floor(ms / 10));
  const cs = totalCs % 100;
  const totalSec = Math.floor(totalCs / 100);
  const h = Math.floor(totalSec / 3600);
  const m = Math.floor((totalSec % 3600) / 60);
  const s = totalSec % 60;
  return `${String(h).padStart(2, '0')}:${String(m).padStart(2, '0')}:${String(s).padStart(2, '0')}.${String(cs).padStart(2, '0')}`;
}

function getLivePosMs() {
  if (!music.running) return 0;
  let pos = posAnchorMs;
  if (music.isPlaying) {
    pos += Math.max(0, performance.now() - posAnchorAt);
  }
  if (music.durationMs > 0) {
    pos = Math.min(music.durationMs, pos);
  }
  return Math.max(0, pos);
}

function key() {
  if (activeAlert) return 'al';
  const a = ACT[act];
  const prefix = a === 'music' ? 'm' : a === 'timer' ? 't' : a === 'stopwatch' ? 's' : 'd';
  return prefix + (ex ? 'e' : 'c');
}

function label() {
  if (activeAlert) {
    return `${activeAlert.title || '提醒'}：${activeAlert.subtitle || ''}`;
  }
  const a = ACT[act];
  const base =
    a === 'music'
      ? `音乐：${music.title || '等待播放'}`
      : a === 'timer'
        ? `番茄钟：${fmtSec(pomo.remainingSec)}`
        : a === 'stopwatch'
          ? `${stopwatch.mode === 'countdown' ? '倒计时' : '秒表'}：${stopwatch.mode === 'countdown' ? fmtSec(stopwatch.countdownRemainingSec) : fmtHmsCs(getLiveStopwatchMs())}`
          : `待办：${todos.filter((t) => !t.done).length} 项未完成`;
  return base + (ex ? '，已展开' : '');
}

function paintMusic() {
  const title = music.title || (music.running ? '等待播放' : '未播放音乐');
  const artist = music.artist || '打开音乐软件即可同步';
  q('#isl-mini-title').textContent = title;
  q('.u459-song').textContent = title;
  q('.u459-artist').textContent = artist;

  const curCover = music.coverDataUrl || '';
  if (curCover !== lastRenderedCover) {
    lastRenderedCover = curCover;
    [q('#isl-cover-sm'), q('#isl-cover-lg')].forEach((img) => {
      if (!img) return;
      if (curCover) {
        img.src = curCover;
        img.style.display = 'block';
      } else {
        img.removeAttribute('src');
        img.style.display = 'none';
      }
    });
  }

  const playing = Boolean(music.running && music.isPlaying);
  isl.classList.toggle('is-paused', !playing);
  const mp = q('[data-a="play"]');
  if (mp) {
    mp.setAttribute('aria-label', playing ? '暂停' : '播放');
    mp.querySelector('path')?.setAttribute(
      'd',
      playing
        ? 'M7 5h3.2v14H7zM13.8 5H17v14h-3.2z'
        : 'M8 5.6v12.8c0 .6.6.9 1.1.6l9.9-6.4c.5-.3.5-.9 0-1.2L9.1 5c-.5-.3-1.1 0-1.1.6Z',
    );
  }

  const posMs = getLivePosMs();
  const durMs = Math.max(0, Number(music.durationMs) || 0);
  const pct = durMs > 0 ? Math.min(100, (posMs / durMs) * 100) : 0;
  q('.u459-p0').textContent = fmtSec(posMs / 1000);
  q('.u459-p1').textContent = durMs > 0 ? `-${fmtSec((durMs - posMs) / 1000)}` : '-0:00';
  bar.style.setProperty('--u459-p', `${pct.toFixed(2)}%`);
}

function paintTimer() {
  qa('.u459-tt').forEach((e) => {
    e.textContent = fmtSec(pomo.remainingSec);
  });
  const total = Math.max(1, Number(pomo.totalSec) || 25 * 60);
  const ratio = Math.max(0, Math.min(1, pomo.remainingSec / total));
  ring.style.strokeDashoffset = (56.55 * (1 - ratio)).toFixed(2);
  const modeEl = q('#isl-pomo-mode');
  if (modeEl) modeEl.textContent = pomo.mode === 'break' ? '休息' : '专注';

  const tp = q('[data-a="pause"]');
  if (tp) {
    tp.classList.toggle('is-paused', !pomo.running);
    tp.setAttribute('aria-label', pomo.running ? '暂停番茄钟' : '开始番茄钟');
  }
  paintSecondary();
}

function buildRuler() {
  if (!rulerTrack || rulerTrack.childElementCount > 0) return;
  for (let m = 1; m <= MAX_MIN; m++) {
    const tick = document.createElement('div');
    tick.className = 'u459-tick';
    tick.dataset.min = String(m);
    if (m % 5 === 0) {
      const sp = document.createElement('span');
      sp.textContent = String(m);
      tick.appendChild(sp);
    }
    rulerTrack.appendChild(tick);
  }
}

function paintRuler(activeMin) {
  if (!rulerTrack) return;
  buildRuler();
  rulerMin = Math.max(1, Math.min(MAX_MIN, activeMin));
  const half = (rulerEl?.clientWidth || 280) / 2;
  const offset = half - (rulerMin - 0.5) * TICK_STEP;
  rulerTrack.style.transform = `translateX(${offset.toFixed(1)}px)`;
  const children = rulerTrack.children;
  for (let i = 0; i < children.length; i++) {
    children[i].classList.toggle('is-lit', i + 1 <= rulerMin);
  }
}

function paintStopwatch() {
  const isCd = stopwatch.mode === 'countdown';
  const liveMs = getLiveStopwatchMs();
  const sec = isCd ? stopwatch.countdownRemainingSec : Math.floor(liveMs / 1000);
  const mini = q('#isl-sw-mini');
  const icon = q('#isl-sw-icon');
  if (mini) {
    mini.textContent = isCd ? fmtSec(sec) : fmtHmsCs(liveMs);
    mini.classList.toggle('u459-org', isCd);
    mini.classList.toggle('u459-grn', !isCd);
  }
  if (icon) icon.classList.toggle('is-sw', !isCd);

  q('[data-a="sw-mode-cd"]')?.classList.toggle('is-on', isCd);
  q('[data-a="sw-mode-cd"]')?.setAttribute('aria-selected', String(isCd));
  q('[data-a="sw-mode-sw"]')?.classList.toggle('is-on', !isCd);
  q('[data-a="sw-mode-sw"]')?.setAttribute('aria-selected', String(!isCd));

  const cdPane = q('#isl-cd-pane');
  const swPane = q('#isl-sw-pane');
  if (cdPane) cdPane.hidden = !isCd;
  if (swPane) swPane.hidden = isCd;

  const meta = q('#isl-sx-meta');
  const laps = stopwatch.laps || [];
  if (meta) {
    meta.textContent = isCd
      ? stopwatch.running
        ? '倒计时进行中'
        : '拖动刻度调节'
      : laps.length > 0
        ? `计次 #${laps.length} · ${fmtHmsCs(laps[laps.length - 1])}`
        : stopwatch.running
          ? '秒表计时中'
          : '精准正计时';
  }

  if (isCd) {
    const cdBtn = q('#isl-cd-btn');
    const cdReadout = q('#isl-cd-readout');
    if (cdBtn) cdBtn.textContent = stopwatch.running ? '暂停' : '开始计时';
    if (cdReadout) cdReadout.textContent = fmtSec(sec);
    const activeMin = Math.max(1, Math.min(MAX_MIN, Math.ceil((stopwatch.running ? sec : stopwatch.countdownTotalSec) / 60)));
    paintRuler(activeMin);
  } else {
    const swBtn = q('#isl-sw-btn');
    const swSec = q('#isl-sw-sec');
    const swReadout = q('#isl-sw-readout');
    const swBadge = q('#isl-sw-badge');
    if (swBtn) swBtn.textContent = stopwatch.running ? '暂停' : '开始计时';
    if (swSec) swSec.textContent = stopwatch.running ? '计次' : '归零';
    if (swReadout) swReadout.textContent = fmtHmsCs(liveMs);
    if (swBadge) swBadge.textContent = `${laps.length} 次计次`;
  }
  paintSecondary();
}

function paintTodo() {
  const active = todos.filter((t) => !t.done);
  const badge = q('#isl-todo-badge');
  const sub = q('#isl-todo-sub');
  const top = q('#isl-todo-top');
  const doneBtn = q('[data-a="todo-done"]');
  if (badge) badge.textContent = `${active.length} 待办`;
  if (sub) sub.textContent = active.length > 0 ? `剩余 ${active.length} 项待办` : '待办清单';
  if (top) top.textContent = active[0]?.text || '全部完成啦';
  if (doneBtn) doneBtn.disabled = active.length === 0;
}

function getSecondaryActivity() {
  if (ex || activeAlert) return null;
  const active = [];
  if (music.running && music.isPlaying) active.push('music');
  if (pomo.running) active.push('timer');
  if (stopwatch.running) active.push('stopwatch');
  const mainAct = ACT[act];
  return active.find((a) => a !== mainAct) || null;
}

function paintSecondary() {
  if (!subPill) return;
  const sec = getSecondaryActivity();
  if (!sec) {
    subPill.classList.remove('is-on', 'is-circle');
    subPill.setAttribute('aria-hidden', 'true');
    subPill.tabIndex = -1;
    lastSubType = '';
    return;
  }

  subPill.classList.add('is-on');
  subPill.classList.toggle('is-circle', sec === 'music');
  subPill.setAttribute('aria-hidden', 'false');
  subPill.tabIndex = 0;
  subPill.dataset.sec = sec;

  if (sec !== lastSubType) {
    lastSubType = sec;
    if (sec === 'timer') {
      subPill.innerHTML =
        '<svg class="u459-ring" viewBox="0 0 24 24" aria-hidden="true"><circle cx="12" cy="12" r="9"/><circle class="fg" cx="12" cy="12" r="9"/></svg><span class="u459-sub-txt u459-org"></span>';
      subPill.setAttribute('aria-label', '切换到番茄钟');
    } else if (sec === 'stopwatch') {
      const isCd = stopwatch.mode === 'countdown';
      subPill.innerHTML =
        `<svg class="u459-sw-icon${isCd ? '' : ' is-sw'}" viewBox="0 0 24 24" aria-hidden="true"><circle cx="12" cy="13" r="7.5" fill="none" stroke="currentColor" stroke-width="2.2"/><path d="M12 9.5v3.8l2.5 1.5M9.5 3h5M12 3v2.5" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round"/></svg><span class="u459-sub-txt ${isCd ? 'u459-org' : 'u459-grn'}"></span>`;
      subPill.setAttribute('aria-label', isCd ? '切换到倒计时' : '切换到秒表');
    } else {
      subPill.innerHTML =
        '<span class="u459-art" aria-hidden="true"><img alt="" /></span><span class="u459-eq" aria-hidden="true"><i></i><i></i><i></i></span>';
      subPill.setAttribute('aria-label', '切换到音乐');
    }
  }

  if (sec === 'timer') {
    const txt = subPill.querySelector('.u459-sub-txt');
    const fg = subPill.querySelector('.fg');
    if (txt) txt.textContent = fmtSec(pomo.remainingSec);
    if (fg) {
      const total = Math.max(1, Number(pomo.totalSec) || 25 * 60);
      const ratio = Math.max(0, Math.min(1, pomo.remainingSec / total));
      fg.style.strokeDashoffset = (56.55 * (1 - ratio)).toFixed(2);
    }
  } else if (sec === 'stopwatch') {
    const txt = subPill.querySelector('.u459-sub-txt');
    const ic = subPill.querySelector('.u459-sw-icon');
    const isCd = stopwatch.mode === 'countdown';
    if (txt) {
      txt.textContent = isCd ? fmtSec(stopwatch.countdownRemainingSec) : fmtHmsCs(getLiveStopwatchMs());
      txt.classList.toggle('u459-org', isCd);
      txt.classList.toggle('u459-grn', !isCd);
    }
    if (ic) ic.classList.toggle('is-sw', !isCd);
  } else if (sec === 'music') {
    const img = subPill.querySelector('img');
    if (img) {
      if (music.coverDataUrl) {
        if (img.src !== music.coverDataUrl) img.src = music.coverDataUrl;
        img.style.display = 'block';
      } else {
        img.removeAttribute('src');
        img.style.display = 'none';
      }
    }
  }

  if (!ex) {
    void invokeCmd('set_island_size', { width: 316, height: SIZE.c[1] });
  }
}

function paintAll() {
  paintMusic();
  paintTimer();
  paintStopwatch();
  paintTodo();
  paintSecondary();
  tap.setAttribute('aria-label', label());
}

function render(announce) {
  const k = key();
  const sz = activeAlert ? SIZE.al : ex ? SIZE[k] : SIZE.c;
  const sec = getSecondaryActivity();

  clearTimeout(collapseTimer);
  if (activeAlert || ex) {
    void invokeCmd('set_island_size', { width: sz[0], height: sz[1] });
  } else {
    const hitW = sec ? 316 : sz[0];
    collapseTimer = setTimeout(() => {
      if (!ex && !activeAlert) void invokeCmd('set_island_size', { width: hitW, height: sz[1] });
    }, rm ? 0 : 350);
  }

  isl.classList.toggle('is-alert-orange', Boolean(activeAlert && activeAlert.accent !== 'green'));
  isl.classList.toggle('is-alert-green', Boolean(activeAlert && activeAlert.accent === 'green'));
  layers.forEach((l) => l.classList.toggle('is-on', l.dataset.v === k));
  isl.style.width = `${sz[0]}px`;
  isl.style.height = `${sz[1]}px`;
  isl.style.borderRadius = `${sz[2]}px`;
  tap.setAttribute('aria-expanded', ex || activeAlert ? 'true' : 'false');
  tap.setAttribute('aria-label', label());
  paintSecondary();
  if (announce) live.textContent = label();
}

function showAlert(payload, temporary = false) {
  clearTimeout(alertTimer);
  clearTimeout(tempDismissTimer);
  if (temporary) isTempIsland = true;
  activeAlert = payload;
  const ic = q('#isl-al-icon');
  const tt = q('#isl-al-title');
  const sb = q('#isl-al-sub');
  if (ic) ic.textContent = payload.icon || '🍅';
  if (tt) tt.textContent = payload.title || 'MeowKeys 提醒';
  if (sb) sb.textContent = payload.subtitle || '';
  render(true);
  nudge(1);
  const ms = Math.max(2500, Math.min(15000, Number(payload.durationMs) || 5500));
  alertTimer = setTimeout(() => dismissAlert(false), ms);
}

function dismissAlert(openTimer = false) {
  if (!activeAlert) return;
  clearTimeout(alertTimer);
  clearTimeout(tempDismissTimer);
  activeAlert = null;
  if (isTempIsland && !openTimer) {
    ex = false;
    render(false);
    tempDismissTimer = setTimeout(() => {
      if (!activeAlert) void invokeCmd('dismiss_temp_island');
    }, rm ? 0 : 340);
    return;
  }
  act = ACT.indexOf('timer');
  ex = Boolean(openTimer);
  render(true);
}

function setEx(v) {
  ex = v;
  render(true);
}

function nudge(dir) {
  if (rm || !at.animate) return;
  at.animate(
    [
      { transform: `translateX(${dir * 14}px)` },
      { transform: `translateX(${-dir * 4}px)`, offset: 0.55 },
      { transform: 'none' },
    ],
    { duration: 520, easing: 'ease-out' },
  );
}

function go(dir, quiet) {
  act = (act + dir + ACT.length) % ACT.length;
  ex = false;
  render(true);
  if (!quiet) nudge(dir);
}

const ACTIONS = {
  pause: () => void emitEvt('pet-pomo-cmd', 'toggle'),
  cancel: () => void emitEvt('pet-pomo-cmd', 'reset'),
  'sw-mode-cd': () => void emitEvt('pet-stopwatch-cmd', { action: 'mode', mode: 'countdown' }),
  'sw-mode-sw': () => void emitEvt('pet-stopwatch-cmd', { action: 'mode', mode: 'stopwatch' }),
  'sw-toggle': () => void emitEvt('pet-stopwatch-cmd', 'toggle'),
  'sw-reset': () => void emitEvt('pet-stopwatch-cmd', 'reset'),
  'sw-sec': () => void emitEvt('pet-stopwatch-cmd', stopwatch.running ? 'lap' : 'reset'),
  play: () => void invokeCmd('media_control', { action: 'play_pause' }),
  prev: () => void invokeCmd('media_control', { action: 'prev' }),
  next: () => void invokeCmd('media_control', { action: 'next' }),
  'todo-done': () => {
    const first = todos.find((t) => !t.done);
    if (!first) return;
    first.done = true;
    saveTodos();
    paintTodo();
  },
  'todo-open': () => void invokeCmd('open_todo_panel'),
  'alert-close': () => dismissAlert(false),
};

root.addEventListener('click', (e) => {
  const bt = e.target.closest('.u459-v button');
  if (!bt || !ACTIONS[bt.dataset.a]) return;
  const had = document.activeElement === bt;
  ACTIONS[bt.dataset.a]();
  if (had && !bt.closest('.u459-v')?.classList.contains('is-on')) {
    tap.focus({ preventScroll: true });
  }
});

q('#isl-seek')?.addEventListener('click', (e) => {
  if (!music.durationMs || !music.canSeek) return;
  const rect = e.currentTarget.getBoundingClientRect();
  const ratio = Math.max(0, Math.min(1, (e.clientX - rect.left) / rect.width));
  void invokeCmd('media_seek', { positionMs: Math.round(ratio * music.durationMs) });
});

let swiped = false;
isl.addEventListener('click', (e) => {
  if (e.target.closest('.u459-v button, #isl-seek, #isl-ruler')) return;
  if (swiped) {
    swiped = false;
    return;
  }
  if (activeAlert) {
    dismissAlert(!isTempIsland);
    return;
  }
  setEx(!ex);
});

tap.addEventListener('keydown', (e) => {
  if (e.key === 'ArrowRight' || e.key === 'ArrowLeft') {
    e.preventDefault();
    go(e.key === 'ArrowRight' ? 1 : -1);
  } else if (e.key === 'Escape' && ex) {
    e.preventDefault();
    e.stopPropagation();
    setEx(false);
  }
});

subPill?.addEventListener('click', () => {
  const target = subPill.dataset.sec;
  const idx = ACT.indexOf(target);
  if (idx >= 0) {
    act = idx;
    ex = false;
    render(true);
    nudge(1);
  }
});

isl.addEventListener(
  'wheel',
  (e) => {
    if (e.target.closest('#isl-ruler')) return;
    e.preventDefault();
    e.stopPropagation();
    const delta = Math.abs(e.deltaX) > Math.abs(e.deltaY) ? e.deltaX : e.deltaY;
    if (!delta) return;
    const now = Date.now();
    if (now - lastWheelSwitchAt < 220) return;
    lastWheelSwitchAt = now;
    go(delta > 0 ? 1 : -1, false);
  },
  { passive: false },
);

// Countdown tick ruler drag & wheel interaction
if (rulerEl) {
  let rulerDrag = null;
  const applyRulerMinutes = (m) => {
    const clamped = Math.max(1, Math.min(MAX_MIN, Math.round(m)));
    if (clamped === rulerMin) return;
    paintRuler(clamped);
    const cdReadout = q('#isl-cd-readout');
    if (cdReadout) cdReadout.textContent = fmtSec(clamped * 60);
    void emitEvt('pet-stopwatch-cmd', { action: 'set_countdown', minutes: clamped });
  };
  rulerEl.addEventListener('pointerdown', (e) => {
    e.stopPropagation();
    if (e.button !== 0) return;
    rulerDrag = { x: e.clientX, startMin: rulerMin };
    rulerEl.classList.add('is-drag');
    try {
      rulerEl.setPointerCapture(e.pointerId);
    } catch {
      // ignore
    }
  });
  rulerEl.addEventListener('pointermove', (e) => {
    if (!rulerDrag) return;
    e.stopPropagation();
    const deltaMin = Math.round((rulerDrag.x - e.clientX) / TICK_STEP);
    applyRulerMinutes(rulerDrag.startMin + deltaMin);
  });
  const endRuler = () => {
    if (!rulerDrag) return;
    rulerDrag = null;
    rulerEl.classList.remove('is-drag');
  };
  rulerEl.addEventListener('pointerup', endRuler);
  rulerEl.addEventListener('pointercancel', endRuler);
  rulerEl.addEventListener(
    'wheel',
    (e) => {
      e.preventDefault();
      e.stopPropagation();
      if (!e.deltaY && !e.deltaX) return;
      const step = (e.deltaY || e.deltaX) > 0 ? 1 : -1;
      applyRulerMinutes(rulerMin + step);
    },
    { passive: false },
  );
}

let down = null;
isl.addEventListener('pointerdown', (e) => {
  if (e.button !== 0 || e.target.closest('.u459-v button, #isl-seek, #isl-ruler')) return;
  const k = root.getBoundingClientRect().width / (root.offsetWidth || 1);
  down = { x: e.clientX, k, dx: 0, id: e.pointerId, cap: false };
  isl.classList.add('is-press');
  at.classList.add('is-drag');
});

isl.addEventListener('pointermove', (e) => {
  if (!down) return;
  down.dx = (e.clientX - down.x) / down.k;
  const d = down.dx;
  const r = Math.sign(d) * Math.min(48, Math.abs(d) * 0.4);
  at.style.transform = `translateX(${r.toFixed(1)}px)`;
  if (Math.abs(d) > 8) {
    isl.classList.remove('is-press');
    if (!down.cap) {
      down.cap = true;
      try {
        isl.setPointerCapture(down.id);
      } catch {
        // ignore
      }
    }
  }
});

function up() {
  if (!down) return;
  const d = down.dx;
  down = null;
  isl.classList.remove('is-press');
  at.classList.remove('is-drag');
  at.style.transform = '';
  if (Math.abs(d) > 36) {
    swiped = true;
    setTimeout(() => {
      swiped = false;
    }, 0);
    go(d < 0 ? 1 : -1, true);
  }
}

isl.addEventListener('pointerup', up);
isl.addEventListener('pointercancel', up);
isl.addEventListener('lostpointercapture', up);
isl.addEventListener('pointerleave', () => {
  if (down && !down.cap) up();
});

window.addEventListener('storage', (e) => {
  if (e.key === TODO_STORAGE_KEY) {
    todos = loadTodos();
    paintTodo();
  }
});

let musicTickTimer = 0;
let swTickTimer = 0;
function syncIslandTimers() {
  const wantMusic = Boolean(music.running && music.isPlaying);
  if (wantMusic && !musicTickTimer) {
    musicTickTimer = setInterval(() => {
      if (music.running && music.isPlaying) paintMusic();
    }, 500);
  } else if (!wantMusic && musicTickTimer) {
    clearInterval(musicTickTimer);
    musicTickTimer = 0;
  }
  const wantSw = Boolean(stopwatch.running && stopwatch.mode === 'stopwatch');
  if (wantSw && !swTickTimer) {
    swTickTimer = setInterval(() => {
      if (stopwatch.running && stopwatch.mode === 'stopwatch') paintStopwatch();
    }, 40);
  } else if (!wantSw && swTickTimer) {
    clearInterval(swTickTimer);
    swTickTimer = 0;
  }
}

async function init() {
  isl.style.transition = 'none';
  paintAll();
  render(false);
  void isl.offsetWidth;
  isl.style.transition = '';

  if (!isTauri) return;

  const initialMusic = await invokeCmd('get_music_state');
  if (initialMusic) {
    currentTrackKey = `${initialMusic.title || ''}::${initialMusic.artist || ''}`;
    if (initialMusic.coverDataUrl && initialMusic.title) {
      putBounded(coverByKey, currentTrackKey, initialMusic.coverDataUrl, 4);
    }
    music = { ...music, ...initialMusic };
    posAnchorMs = Number(music.positionMs || 0);
    posAnchorAt = performance.now();
    paintMusic();
  }

  await listenEvt('pet-music', (next) => {
    if (!next) return;
    const trkKey = `${next.title || ''}::${next.artist || ''}`;
    const keyChanged = trkKey !== currentTrackKey;
    currentTrackKey = trkKey;
    if (next.coverDataUrl && next.title) {
      putBounded(coverByKey, trkKey, next.coverDataUrl, 4);
    }
    const coverDataUrl = !next.running ? null : next.coverDataUrl || coverByKey.get(trkKey) || null;
    const nextPos = Number(next.positionMs || 0);
    if (keyChanged || nextPos !== (music.positionMs || 0) || Boolean(next.isPlaying) !== Boolean(music.isPlaying)) {
      posAnchorMs = nextPos;
      posAnchorAt = performance.now();
    }
    music = { ...music, ...next, coverDataUrl };
    paintMusic();
    paintSecondary();
    syncIslandTimers();
  });

  await listenEvt('pet-music-cover', (payload) => {
    const pKey = typeof payload === 'object' && payload !== null ? payload.key || '' : '';
    const pCover = typeof payload === 'object' && payload !== null ? payload.coverDataUrl || null : payload || null;
    if (pKey && pCover) {
      putBounded(coverByKey, pKey, pCover, 4);
    } else if (!pCover && pKey && coverByKey.has(pKey)) {
      return;
    }
    const curKey = `${music.title || ''}::${music.artist || ''}`;
    if (!pKey || pKey === currentTrackKey || pKey === curKey) {
      music.coverDataUrl = pCover;
      paintMusic();
    }
  });

  await listenEvt('pet-pomo-state', (next) => {
    if (!next) return;
    const wasRunning = pomo.running;
    pomo = { ...pomo, ...next };
    paintTimer();
    if (!wasRunning && pomo.running && ACT[act] !== 'timer') {
      act = ACT.indexOf('timer');
      ex = false;
      render(true);
      nudge(1);
    }
  });

  await listenEvt('pet-stopwatch-state', (next) => {
    if (!next) return;
    const wasRunning = stopwatch.running;
    stopwatch = { ...stopwatch, ...next };
    swAnchorMs = Number(next.elapsedMs ?? (next.elapsedSec || 0) * 1000);
    swAnchorAt = performance.now();
    paintStopwatch();
    syncIslandTimers();
    if (!wasRunning && stopwatch.running && ACT[act] !== 'stopwatch') {
      act = ACT.indexOf('stopwatch');
      ex = false;
      render(true);
      nudge(1);
    }
  });

  await listenEvt('pet-island-alert', (payload) => {
    if (payload) showAlert(payload, false);
  });

  await emitEvt('pet-pomo-sync-req', true);

  try {
    const pending = await invokeCmd('take_pending_island_alert');
    if (pending?.alert) {
      showAlert(pending.alert, Boolean(pending.temporary));
    }
  } catch {
    // ignore
  }
  syncIslandTimers();
}

void init();

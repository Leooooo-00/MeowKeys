// Clack Clack Enhancements Layer:
// Monochrome HUD under keyboard, separate Enhancements window in Tauri,
// live pose-tracked accessories, themes, WPM Rage FX, Pomodoro & Water Reminder,
// Daily Stats, Combo Easter Eggs, Feed Fish, Music Bounce & Custom Sound/Breed JSON.

import { isTauri, invokeCmd, listenEvt, putBounded, parseLrc, DEFAULT_CFG } from './shared.js';
import { extractAccentColor, deriveCoverTheme } from './music-theme.js';
import { initHudDock } from './hud-dock.js';

const STORAGE_CFG_KEY = 'clack-clack.enhancements.cfg';
const STORAGE_STATS_KEY = 'clack-clack.enhancements.stats';

const THEME_FILTERS = {
  default: 'none',
  retro: 'sepia(0.38) contrast(1.04) saturate(0.88)',
  obsidian: 'brightness(0.45) contrast(1.22) saturate(0.25)',
  sakura: 'sepia(0.32) hue-rotate(308deg) saturate(1.55) brightness(1.03)',
  matcha: 'sepia(0.34) hue-rotate(62deg) saturate(1.28) brightness(0.98)',
  glacier: 'sepia(0.28) hue-rotate(172deg) saturate(1.42) brightness(1.02)',
  lavender: 'sepia(0.32) hue-rotate(232deg) saturate(1.42) brightness(1.0)',
  cyber: 'sepia(0.36) hue-rotate(192deg) saturate(1.9) contrast(1.12)',
};

let cfg = { ...DEFAULT_CFG };
let stats = { date: '', todayKeys: 0, todayClicks: 0, peakWpm: 0, currentWpm: 0, breedSeconds: {} };
let music = {
  running: false,
  source: '',
  sessionId: '',
  sessions: [],
  title: '',
  artist: '',
  album: '',
  coverDataUrl: null,
  isPlaying: false,
  canSeek: false,
  positionMs: 0,
  durationMs: 0,
  audioPeak: 0,
  beat: false,
  volume: 1,
  muted: false,
};
let drawerOpen = false;
let activeTab = 'stats';

// Synced LRC lyrics state
const lrcCache = new Map();
const coverByKey = new Map();
let barWaveBars = [];
let currentTrackKey = '';
let currentLrcLines = [];
let posAnchorMs = 0;
let posAnchorAt = performance.now();
let smoothPeak = 0;
let nodImpulse = 0;
let nodVal = 0;
let nodSway = 0;
let lastNodAt = performance.now();
let lastBarAccentCover = '';
let lastBarCoverUrl = undefined;
let renderedLrcSig = '';
let activeLrcIdx = -1;
const LRC_ROW_H = 26;
let lastBgIsLight = false;
let lastBarCoverWheelAt = 0;
let volLockUntil = 0;
let wakeOverlayLoop = null;

// Proactive 2-sentence speech bubble state
const PROACTIVE_LINES = [
  ['工作辛苦啦，我一直在这里陪着你呢~', '记得活动一下肩膀和脖子哦。'],
  ['刚才那阵敲键盘好带感！', '要不要喝口水休息半分钟？'],
  ['盯屏幕有点久了喵~', '看看窗外或者远方放松一下眼睛吧。'],
  ['今天的你也在认真努力呀！', '有什么想聊的随时双击我打开对话框~'],
  ['键盘声听起来很有节奏感呢。', '需要灵感的话也可以问我哦。'],
  ['喵呜~ 悄悄伸个懒腰！', '别忘了保存手头正在做的文件呀。'],
  ['阳光还是灯光下都要注意坐姿哦。', '我就在桌面上守着你~'],
  ['如果有点累了就放首喜欢的歌吧。', '我会跟着节奏陪你一起摇摆的！'],
  ['效率满满的一天！', '等忙完这一段记得奖励自己一下~'],
  ['喵？刚才是不是走神了一下下？', '没关系，深呼吸一口继续加油！'],
];
let petBubbleSide = 'left';
let bubbleElapsedSec = 0;
let bubbleFirstShown = false;
let bubbleTimers = [];

function positionSpeechBubble(box) {
  if (!box) return;
  const s = Number(window.__CLACK_LIVE__?.settings?.scale) || 1;
  const headCenterX = 214;
  const headHalfW = 58 * s;
  const headTopY = 210 - 78 * s;
  const headFaceY = 210 - 42 * s;

  const vw = window.innerWidth || 564;
  const vh = window.innerHeight || 480;
  const gap = 10;
  const pad = 6;
  const leftSafe = 84 + pad;
  const rightSafe = vw - 144 - pad;
  const clamp = (v, lo, hi) => Math.max(lo, Math.min(hi, v));

  const lyricsEl = document.getElementById('clack-float-lyrics');
  const barEl = document.getElementById('clack-music-bar');
  const minTop = lyricsEl?.classList.contains('visible')
    ? 116
    : barEl?.classList.contains('visible')
      ? 60
      : 10;

  // 靠近屏幕边缘一侧（petBubbleSide 是远离边缘的一侧，因此取反）
  const side = petBubbleSide === 'right' ? 'left' : 'right';
  const availLeft = Math.floor(headCenterX - headHalfW - gap - leftSafe);
  const availRight = Math.floor(rightSafe - (headCenterX + headHalfW + gap));
  const availSide = side === 'right' ? availRight : availLeft;

  let x;
  let y;
  if (availSide >= 108) {
    // State 1: 不避让（靠屏幕边缘侧边）— 固定宽度与安全边距内，不超出屏幕
    box.style.maxWidth = '132px';
    const bw = box.offsetWidth || 132;
    const bh = box.offsetHeight || 48;
    x =
      side === 'right'
        ? Math.min(rightSafe - bw, headCenterX + headHalfW + gap)
        : Math.max(leftSafe, headCenterX - headHalfW - gap - bw);
    y = clamp(headFaceY - bh * 0.5, minTop, Math.max(minTop, vh - bh - 46 - pad));
  } else {
    // State 2: 避让（头顶）— 靠边缘侧空间不足时整体切到头顶上方安全区内
    box.style.maxWidth = '168px';
    const bw = box.offsetWidth || 168;
    const bh = box.offsetHeight || 48;
    const rawX = side === 'right' ? rightSafe - bw : leftSafe;
    x = clamp(rawX, leftSafe, Math.max(leftSafe, rightSafe - bw));
    y = Math.max(pad, headTopY - gap - bh);
  }

  box.style.left = `${Math.round(x)}px`;
  box.style.top = `${Math.round(y)}px`;
  box.style.right = 'auto';
}

function repositionVisibleBubble() {
  const box = document.getElementById('clack-speech-bubble');
  if (box?.classList.contains('visible')) {
    positionSpeechBubble(box);
  }
}

function clearBubbleTimers() {
  for (const t of bubbleTimers) clearTimeout(t);
  bubbleTimers = [];
}

async function showProactiveBubble(customPair) {
  const box = document.getElementById('clack-speech-bubble');
  const txt = document.getElementById('clack-speech-text');
  if (!box || !txt) return;
  clearBubbleTimers();

  if (isTauri) {
    const side = await invokeCmd('get_pet_screen_side');
    if (side === 'left' || side === 'right') petBubbleSide = side;
  }

  const pair = Array.isArray(customPair) && customPair.length === 2
    ? customPair
    : PROACTIVE_LINES[Math.floor(Math.random() * PROACTIVE_LINES.length)];
  box.classList.remove('side-left', 'side-right');
  box.classList.add(petBubbleSide === 'right' ? 'side-right' : 'side-left');
  txt.classList.remove('swap');
  txt.textContent = pair[0];
  positionSpeechBubble(box);
  box.classList.add('visible');

  bubbleTimers.push(
    setTimeout(() => {
      txt.classList.add('swap');
      bubbleTimers.push(
        setTimeout(() => {
          txt.textContent = pair[1];
          txt.classList.remove('swap');
          positionSpeechBubble(box);
        }, 180),
      );
    }, 3800),
  );

  bubbleTimers.push(
    setTimeout(() => {
      box.classList.remove('visible');
    }, 8200),
  );
}

function updatePosAnchor(next, keyChanged) {
  const nextPos = Number(next?.positionMs || 0);
  if (keyChanged || nextPos !== (music.positionMs || 0) || Boolean(next?.isPlaying) !== Boolean(music.isPlaying)) {
    posAnchorMs = nextPos;
    posAnchorAt = performance.now();
  }
}

function getLivePositionMs() {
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

function applyBarAccent(dataUrl) {
  const bar = document.getElementById('clack-music-bar');
  if (!bar) return;
  if (!dataUrl) {
    lastBarAccentCover = '';
    bar.style.removeProperty('--bar-accent');
    bar.style.removeProperty('--bar-tint-rgb');
    bar.style.removeProperty('--bar-border');
    bar.style.removeProperty('--bar-track');
    bar.style.removeProperty('--bar-btn-bg');
    bar.style.removeProperty('--bar-shadow');
    return;
  }
  if (dataUrl === lastBarAccentCover) return;
  lastBarAccentCover = dataUrl;
  void extractAccentColor(dataUrl).then((color) => {
    if (dataUrl !== lastBarAccentCover) return;
    const theme = deriveCoverTheme(color);
    bar.style.setProperty('--bar-accent', theme.accent);
    bar.style.setProperty('--bar-tint-rgb', theme.barTintRgb);
    bar.style.setProperty('--bar-border', theme.barBorder);
    bar.style.setProperty('--bar-track', theme.accentSoft);
    bar.style.setProperty('--bar-btn-bg', theme.accentSoft);
    bar.style.setProperty('--bar-shadow', theme.barShadow);
  });
}

// Pomodoro, stopwatch & water reminder state
let pomoState = { running: false, mode: 'work', remainingSec: 25 * 60, deadlineMs: null };
let stopwatchState = {
  mode: 'countdown',
  running: false,
  elapsedMs: 0,
  startedAtMs: null,
  countdownTotalSec: 15 * 60,
  countdownRemainingSec: 15 * 60,
  deadlineMs: null,
  laps: [],
};
let waterRemainingSec = 45 * 60;
let waterDeadlineMs = null;

// Particles & combo state
const particles = [];
const comboNotices = [];
let seenPulseId = 0;
let lastCtrlAt = 0;
let pendingCatClickTimer = 0;
let customSoundActive = false;
let customAudioCtx = null;
const feedFishMeowBuffers = new Map();
let customAudioBuffer = null;

function loadLocalCfg() {
  try {
    const raw = localStorage.getItem(STORAGE_CFG_KEY);
    return raw ? { ...DEFAULT_CFG, ...JSON.parse(raw) } : { ...DEFAULT_CFG };
  } catch {
    return { ...DEFAULT_CFG };
  }
}

async function saveCfg(next) {
  const previous = cfg;
  cfg = { ...cfg, ...next };
  try {
    if (isTauri) cfg = (await invokeCmd('patch_enhancements_config', { patch: next })) || cfg;
    else localStorage.setItem(STORAGE_CFG_KEY, JSON.stringify(cfg));
    applyCanvasTheme();
    renderDrawerBody();
  } catch (error) {
    cfg = previous;
    if (Object.hasOwn(next, 'waterReminderMin')) {
      waterRemainingSec = cfg.waterReminderMin * 60;
      waterDeadlineMs = cfg.waterReminderMin > 0 ? Date.now() + waterRemainingSec * 1000 : null;
    }
    applyCanvasTheme();
    showToast('设置保存失败，请检查磁盘空间或文件权限');
    console.error('Enhancement config save failed', error);
    renderDrawerBody();
  }
}

function getStopwatchElapsedMs() {
  if (!stopwatchState.running || stopwatchState.startedAtMs == null) {
    return stopwatchState.elapsedMs;
  }
  return stopwatchState.elapsedMs + Math.max(0, Date.now() - stopwatchState.startedAtMs);
}

function getStopwatchDisplaySec() {
  if (stopwatchState.mode === 'countdown') {
    if (!stopwatchState.running || stopwatchState.deadlineMs == null) {
      return stopwatchState.countdownRemainingSec;
    }
    return Math.max(0, Math.ceil((stopwatchState.deadlineMs - Date.now()) / 1000));
  }
  return Math.floor(getStopwatchElapsedMs() / 1000);
}

function getCountdownRemainingSec() {
  if (!stopwatchState.running || stopwatchState.deadlineMs == null) {
    return stopwatchState.countdownRemainingSec;
  }
  return Math.max(0, Math.ceil((stopwatchState.deadlineMs - Date.now()) / 1000));
}

function syncHudStopwatchText() {
  const el = document.getElementById('hud-stopwatch-time');
  if (el) el.textContent = formatTime(getStopwatchDisplaySec());
}

function broadcastStopwatchState() {
  if (!isTauri) return;
  const elapsedMs = getStopwatchElapsedMs();
  void invokeCmd('plugin:event|emit_to', {
    target: { kind: 'AnyLabel', label: 'island' },
    event: 'pet-stopwatch-state',
    payload: {
      mode: stopwatchState.mode,
      running: stopwatchState.running,
      elapsedMs,
      elapsedSec: Math.floor(elapsedMs / 1000),
      countdownTotalSec: stopwatchState.countdownTotalSec,
      countdownRemainingSec: getCountdownRemainingSec(),
      laps: stopwatchState.laps,
    },
  });
}

function setStopwatchRunning(running) {
  if (stopwatchState.mode === 'countdown') {
    if (running) {
      if (stopwatchState.countdownRemainingSec <= 0) {
        stopwatchState.countdownRemainingSec = stopwatchState.countdownTotalSec;
      }
      stopwatchState.deadlineMs = Date.now() + Math.max(1, stopwatchState.countdownRemainingSec) * 1000;
      stopwatchState.running = true;
    } else {
      if (stopwatchState.deadlineMs != null) {
        stopwatchState.countdownRemainingSec = Math.max(
          0,
          Math.ceil((stopwatchState.deadlineMs - Date.now()) / 1000),
        );
      }
      stopwatchState.deadlineMs = null;
      stopwatchState.running = false;
    }
  } else {
    if (running) {
      if (!stopwatchState.running) {
        stopwatchState.startedAtMs = Date.now();
        stopwatchState.running = true;
      }
    } else {
      if (stopwatchState.running && stopwatchState.startedAtMs != null) {
        stopwatchState.elapsedMs += Math.max(0, Date.now() - stopwatchState.startedAtMs);
      }
      stopwatchState.startedAtMs = null;
      stopwatchState.running = false;
    }
  }
  syncHudStopwatchText();
  broadcastStopwatchState();
}

function resetStopwatch() {
  stopwatchState.running = false;
  stopwatchState.startedAtMs = null;
  stopwatchState.deadlineMs = null;
  if (stopwatchState.mode === 'countdown') {
    stopwatchState.countdownRemainingSec = stopwatchState.countdownTotalSec;
  } else {
    stopwatchState.elapsedMs = 0;
    stopwatchState.laps = [];
  }
  syncHudStopwatchText();
  broadcastStopwatchState();
}

function setTimerMode(nextMode) {
  if (nextMode !== 'countdown' && nextMode !== 'stopwatch') return;
  if (stopwatchState.mode === nextMode) return;
  setStopwatchRunning(false);
  stopwatchState.mode = nextMode;
  syncHudStopwatchText();
  broadcastStopwatchState();
}

function setCountdownMinutes(minutes) {
  const m = Math.max(1, Math.min(60, Math.round(Number(minutes) || 15)));
  stopwatchState.running = false;
  stopwatchState.deadlineMs = null;
  stopwatchState.countdownTotalSec = m * 60;
  stopwatchState.countdownRemainingSec = m * 60;
  syncHudStopwatchText();
  broadcastStopwatchState();
}

function addStopwatchLap() {
  if (stopwatchState.mode !== 'stopwatch' || !stopwatchState.running) return;
  const ms = getStopwatchElapsedMs();
  stopwatchState.laps = [...stopwatchState.laps.slice(-19), ms];
  broadcastStopwatchState();
}

function broadcastPomoState() {
  if (!isTauri) return;
  const totalSec = (pomoState.mode === 'break' ? cfg.pomodoroBreakMin : cfg.pomodoroWorkMin) * 60;
  void invokeCmd('plugin:event|emit_to', {
    target: { kind: 'AnyLabel', label: 'island' },
    event: 'pet-pomo-state',
    payload: {
      running: pomoState.running,
      mode: pomoState.mode,
      remainingSec: pomoState.remainingSec,
      totalSec,
    },
  });
}

function setPomodoroRunning(running) {
  const wasRunning = pomoState.running;
  if (running) {
    pomoState.deadlineMs = Date.now() + Math.max(0, pomoState.remainingSec) * 1000;
    pomoState.running = true;
  } else {
    if (pomoState.deadlineMs != null) {
      pomoState.remainingSec = Math.max(0, Math.ceil((pomoState.deadlineMs - Date.now()) / 1000));
    }
    pomoState.deadlineMs = null;
    pomoState.running = false;
  }
  document.getElementById('hud-pomo-pill')?.classList.toggle('is-run', pomoState.running);
  broadcastPomoState();
  if (running && !wasRunning) {
    const mins = Math.max(1, Math.ceil(pomoState.remainingSec / 60));
    playChime(CHIME_PRESETS.start);
    if (pomoState.mode === 'work') {
      showToast(`🍅 专注开始（${mins} 分钟），加油！`);
      void showProactiveBubble([`开始专注啦（${mins} 分钟）~`, '小猫会安静陪着你一起冲！']);
      emitIslandAlert({
        icon: '🍅',
        title: `开始专注 · ${mins} 分钟`,
        subtitle: '保持节奏，小猫陪着一起冲~',
        accent: 'orange',
        durationMs: 4200,
      });
    } else {
      showToast(`☕ 休息开始（${mins} 分钟），放松一下~`);
      emitIslandAlert({
        icon: '☕',
        title: `开始休息 · ${mins} 分钟`,
        subtitle: '活动一下肩膀、看看远方吧~',
        accent: 'green',
        durationMs: 4200,
      });
    }
  }
}

function resetPomodoro() {
  pomoState.running = false;
  pomoState.deadlineMs = null;
  pomoState.mode = 'work';
  pomoState.remainingSec = cfg.pomodoroWorkMin * 60;
  document.getElementById('hud-pomo-pill')?.classList.remove('is-run');
  broadcastPomoState();
}

function applyCanvasTheme() {
  const mainCanvas = document.querySelector('#app canvas:not(.clack-fx-canvas)');
  if (mainCanvas) mainCanvas.style.filter = 'none';
  window.__CLACK_PERIPHERAL_FILTER__ = THEME_FILTERS[cfg.theme] || 'none';
}

function showToast(msg) {
  const el = document.getElementById('clack-toast');
  if (!el) return;
  el.textContent = msg;
  el.classList.add('show');
  clearTimeout(el._t);
  el._t = setTimeout(() => el.classList.remove('show'), 2600);
}

const CHIME_PRESETS = {
  start: [
    [523.25, 0, 0.14, 0.08],
    [659.25, 0.11, 0.22, 0.09],
  ],
  workDone: [
    [587.33, 0, 0.15, 0.1],
    [783.99, 0.13, 0.15, 0.1],
    [1046.5, 0.26, 0.36, 0.11],
    [783.99, 0.56, 0.14, 0.08],
    [1046.5, 0.68, 0.38, 0.1],
  ],
  breakDone: [
    [523.25, 0, 0.14, 0.09],
    [659.25, 0.12, 0.14, 0.09],
    [783.99, 0.24, 0.32, 0.1],
  ],
};

function playChime(steps) {
  try {
    const Ctx = window.AudioContext || window.webkitAudioContext;
    if (!Ctx) return;
    customAudioCtx ||= new Ctx();
    if (customAudioCtx.state === 'suspended') {
      void customAudioCtx.resume();
    }
    const now = customAudioCtx.currentTime;
    for (const [freq, offset, dur, vol] of steps) {
      const osc = customAudioCtx.createOscillator();
      const gain = customAudioCtx.createGain();
      osc.type = 'sine';
      osc.frequency.value = freq;
      const t0 = now + offset;
      gain.gain.setValueAtTime(0.0001, t0);
      gain.gain.linearRampToValueAtTime(vol, t0 + 0.015);
      gain.gain.exponentialRampToValueAtTime(0.0008, t0 + dur);
      osc.connect(gain);
      gain.connect(customAudioCtx.destination);
      osc.start(t0);
      osc.stop(t0 + dur + 0.02);
    }
  } catch {
    // ignore
  }
}

function emitIslandAlert(alert) {
  if (!isTauri) return;
  void invokeCmd('notify_island_alert', { alert });
}

function playBeep(freq = 660, duration = 0.14) {
  try {
    const Ctx = window.AudioContext || window.webkitAudioContext;
    if (!Ctx) return;
    customAudioCtx ||= new Ctx();
    const osc = customAudioCtx.createOscillator();
    const gain = customAudioCtx.createGain();
    osc.frequency.value = freq;
    gain.gain.setValueAtTime(0.08, customAudioCtx.currentTime);
    gain.gain.exponentialRampToValueAtTime(0.001, customAudioCtx.currentTime + duration);
    osc.connect(gain);
    gain.connect(customAudioCtx.destination);
    osc.start();
    osc.stop(customAudioCtx.currentTime + duration);
  } catch {
    // ignore
  }
}

function playCustomSound() {
  if (!customAudioBuffer || !customAudioCtx) return;
  try {
    const src = customAudioCtx.createBufferSource();
    src.buffer = customAudioBuffer;
    src.playbackRate.value = 0.96 + Math.random() * 0.08;
    const g = customAudioCtx.createGain();
    g.gain.value = 0.7;
    src.connect(g);
    g.connect(customAudioCtx.destination);
    src.start();
  } catch {
    // ignore
  }
}

async function playCatMeow() {
  try {
    const Ctx = window.AudioContext || window.webkitAudioContext;
    if (!Ctx) return;
    customAudioCtx ||= new Ctx();
    const breed = String(window.__CLACK_LIVE__?.settings?.breed || 'black').toLowerCase();
    const soundFile = ['huangzongzi', 'wangcai', 'ragdoll', 'lihua'].includes(breed)
      ? 'hungry-cat.mp3'
      : 'cat-meow.mp3';
    if (!feedFishMeowBuffers.has(soundFile)) {
      const bufferPromise = fetch(`/assets/${soundFile}`)
        .then((response) => {
          if (!response.ok) throw new Error('Cat vocalization audio unavailable');
          return response.arrayBuffer();
        })
        .then((data) => customAudioCtx.decodeAudioData(data))
        .catch((error) => {
          feedFishMeowBuffers.delete(soundFile);
          throw error;
        });
      feedFishMeowBuffers.set(soundFile, bufferPromise);
    }
    const buffer = await feedFishMeowBuffers.get(soundFile);
    if (customAudioCtx.state !== 'running') await customAudioCtx.resume();
    const source = customAudioCtx.createBufferSource();
    const gain = customAudioCtx.createGain();
    source.buffer = buffer;
    gain.gain.value = 0.7;
    source.connect(gain);
    gain.connect(customAudioCtx.destination);
    source.start();
  } catch {
    // Keep the fish-feeding interaction usable if audio playback is unavailable.
  }
}

function triggerFeedFish() {
  void playCatMeow();
  for (let i = 0; i < 12; i++) {
    particles.push({
      x: 230 + (Math.random() - 0.5) * 90,
      y: 250 + (Math.random() - 0.5) * 30,
      vx: (Math.random() - 0.5) * 1.4,
      vy: -1.2 - Math.random() * 1.5,
      text: i % 3 === 0 ? '🐟' : '❤️',
      life: 1.0,
    });
  }
  wakeOverlayLoop?.();
}

function triggerCombo(text) {
  comboNotices.push({ x: 230, y: 112, text, life: 1.0 });
  for (let i = 0; i < 6; i++) {
    particles.push({
      x: 230 + (Math.random() - 0.5) * 60,
      y: 160,
      vx: (Math.random() - 0.5) * 1.6,
      vy: -1.1 - Math.random(),
      text: '✨',
      life: 1.0,
    });
  }
  wakeOverlayLoop?.();
}

function handleInputFrame(frame) {
  if (!frame || frame.paused || frame.privacy || frame.systemPrivacy) return;

  const keys = frame.keys || [];
  const hasCtrl = keys.includes('ControlLeft') || keys.includes('ControlRight');
  if (hasCtrl) lastCtrlAt = Date.now();

  for (const p of frame.pulses || []) {
    if (p.id <= seenPulseId) continue;
    seenPulseId = p.id;
    if (!p.code.startsWith('Mouse') && !p.code.startsWith('Wheel')) {
      if (customSoundActive) playCustomSound();
      if (hasCtrl || Date.now() - lastCtrlAt < 180) {
        if (p.code === 'KeyS') triggerCombo('💾 已保存!');
        else if (p.code === 'KeyZ') triggerCombo('↩️ 撤回!');
      }
    }
  }
}

function formatTime(sec) {
  const m = Math.floor(sec / 60);
  const s = sec % 60;
  return `${String(m).padStart(2, '0')}:${String(s).padStart(2, '0')}`;
}

function formatClock(date = new Date()) {
  const h = String(date.getHours()).padStart(2, '0');
  const m = String(date.getMinutes()).padStart(2, '0');
  return `${h}:${m}`;
}

async function fetchLyricsForTrack(title, artist) {
  const key = `${title}::${artist}`;
  currentTrackKey = key;
  currentLrcLines = [];
  if (!title) return;

  if (lrcCache.has(key)) {
    currentLrcLines = lrcCache.get(key) || [];
    return;
  }

  if (isTauri) {
    const payload = await invokeCmd('get_current_lyrics');
    if (payload && payload.key === key && payload.lrc) {
      const parsed = parseLrc(payload.lrc);
      putBounded(lrcCache, key, parsed, 12);
      if (currentTrackKey === key) {
        currentLrcLines = parsed;
        updateMusicBar();
      }
    }
    return;
  }

  try {
    const q = encodeURIComponent(`${title} ${artist}`.trim());
    const res = await fetch(`https://lrclib.net/api/search?q=${q}`);
    if (!res.ok) return;
    const list = await res.json();
    const hit = Array.isArray(list) ? list.find((item) => item?.syncedLyrics) : null;
    const parsed = hit ? parseLrc(hit.syncedLyrics) : [];
    putBounded(lrcCache, key, parsed, 12);
    if (currentTrackKey === key) {
      currentLrcLines = parsed;
    }
  } catch {
    putBounded(lrcCache, key, [], 12);
  }
}

function getCurrentLyricIndex() {
  if (!music.running || currentLrcLines.length === 0) return -1;
  const posSec = getLivePositionMs() / 1000;
  let idx = 0;
  for (let i = 0; i < currentLrcLines.length; i++) {
    if (currentLrcLines[i].time <= posSec) idx = i;
    else break;
  }
  return idx;
}

function syncFloatingLyrics(showBar) {
  const floatBox = document.getElementById('clack-float-lyrics');
  const floatList = document.getElementById('clack-float-list');
  if (!floatBox || !floatList) return;

  const hasLines = currentLrcLines.length > 0;
  const showFloat = Boolean(cfg.showLyrics && music.running && (hasLines || music.title));
  floatBox.classList.toggle('visible', showFloat);
  floatBox.classList.toggle('bar-hidden', !showBar);
  floatBox.classList.toggle('theme-light', lastBgIsLight);
  floatBox.classList.toggle('theme-dark', !lastBgIsLight);
  if (!showFloat) return;

  const lines = hasLines ? currentLrcLines.map((l) => l.text) : [music.title];
  const sig = `${currentTrackKey}|${lines.length}|${lines[0] || ''}`;
  const targetIdx = hasLines ? Math.max(0, getCurrentLyricIndex()) : 0;

  if (sig !== renderedLrcSig) {
    renderedLrcSig = sig;
    activeLrcIdx = -1;
    floatList.classList.add('no-anim');
    floatList.innerHTML = '';
    for (const text of lines) {
      const row = document.createElement('div');
      row.className = 'clack-lrc-row';
      const inner = document.createElement('span');
      inner.className = 'clack-lrc-inner';
      inner.textContent = text;
      row.appendChild(inner);
      floatList.appendChild(row);
    }
    applyLyricRowState(floatList, targetIdx);
    activeLrcIdx = targetIdx;
    requestAnimationFrame(() => floatList.classList.remove('no-anim'));
    return;
  }

  if (targetIdx !== activeLrcIdx) {
    applyLyricRowState(floatList, targetIdx);
    activeLrcIdx = targetIdx;
  }
}

function applyLyricRowState(floatList, idx) {
  const rows = floatList.children;
  for (let i = 0; i < rows.length; i++) {
    const row = rows[i];
    const isAct = i === idx;
    row.classList.toggle('active', isAct);
    row.classList.toggle('passed', i < idx);
    const inner = row.firstElementChild;
    if (!inner) continue;
    inner.classList.remove('marquee');
    if (isAct) {
      const overflow = inner.scrollWidth - row.clientWidth;
      if (overflow > 4) {
        inner.style.setProperty('--marquee-shift', `-${overflow + 14}px`);
        inner.classList.add('marquee');
      }
    }
  }
  floatList.style.transform = `translate3d(0, ${-idx * LRC_ROW_H}px, 0)`;
}

function updateMusicBar() {
  const bar = document.getElementById('clack-music-bar');
  const txt = document.getElementById('clack-music-text');
  const sub = document.getElementById('clack-music-sub');
  const cover = document.getElementById('clack-music-cover');
  const prog = document.getElementById('clack-music-prog-fill');
  const playBtn = document.getElementById('m-play');

  const showBar = cfg.showTopMusicBar !== false && music.running;
  if (bar) {
    bar.classList.toggle('visible', showBar);
    bar.style.opacity = '1';
    bar.style.setProperty('--bar-opacity', String(Math.max(0.2, Math.min(0.9, Number(cfg.musicBarOpacity ?? 0.58)))));
  }
  const hudEl = document.getElementById('clack-hud');
  if (hudEl) {
    hudEl.classList.toggle('theme-light', lastBgIsLight);
    hudEl.classList.toggle('theme-dark', !lastBgIsLight);
  }
  syncFloatingLyrics(showBar);

  if (!bar || !txt || !showBar) return;

  applyBarAccent(music.coverDataUrl);
  const trackText = music.title
    ? `${music.isPlaying ? '' : '▶ '}${music.title}`
    : `${music.source || '酷狗音乐'} · 等待播放`;
  txt.textContent = trackText;
  if (sub) sub.textContent = music.artist || (music.source ? `来源：${music.source}` : '等待播放');
  if (playBtn) playBtn.textContent = music.isPlaying ? '⏸' : '▶';

  const nextCover = music.coverDataUrl || '';
  if (cover && nextCover !== lastBarCoverUrl) {
    lastBarCoverUrl = nextCover;
    if (nextCover) {
      const img = document.createElement('img');
      img.src = nextCover;
      img.alt = '';
      cover.replaceChildren(img);
    } else {
      cover.textContent = '♪';
    }
  }
  if (prog) {
    const livePos = getLivePositionMs();
    const pct = music.durationMs > 0 ? Math.min(100, (livePos / music.durationMs) * 100) : 0;
    prog.style.width = `${pct.toFixed(1)}%`;
  }
  const pk = music.audioPeak || 0;
  const now = performance.now();
  const mid = 3;
  barWaveBars.forEach((b, i) => {
    const dist = 1 - Math.abs(i - mid) / 4;
    const h = pk > 0.01 ? Math.min(17, 3 + pk * 34 * dist * (0.5 + 0.5 * Math.abs(Math.sin(now / 105 + i)))) : 3;
    b.style.height = `${h.toFixed(1)}px`;
  });
}

async function setDrawerOpen(open) {
  drawerOpen = open;
  const drawer = document.getElementById('clack-drawer');
  const hud = document.getElementById('clack-hud');
  if (drawer) drawer.classList.toggle('open', open);
  if (hud) hud.classList.toggle('open', open);
  if (open) renderDrawerBody();
}

function renderDrawerBody() {
  const body = document.getElementById('clack-drawer-body');
  if (!body) return;

  if (activeTab === 'stats') {
    body.innerHTML = `
      <div class="clack-stat-grid">
        <div class="clack-stat-box"><div>今日敲键</div><div class="clack-stat-val">${stats.todayKeys ?? 0}</div></div>
        <div class="clack-stat-box"><div>今日点击</div><div class="clack-stat-val">${stats.todayClicks ?? 0}</div></div>
        <div class="clack-stat-box"><div>实时 WPM</div><div class="clack-stat-val">${stats.currentWpm ?? 0}</div></div>
        <div class="clack-stat-box"><div>峰值 WPM</div><div class="clack-stat-val">${stats.peakWpm ?? 0}</div></div>
      </div>
      <div class="clack-row"><span style="font-size:11px;color:#6c6863">浏览器演示统计</span><button class="clack-btn" id="e-reset-stats">清零</button></div>
    `;
    body.querySelector('#e-reset-stats')?.addEventListener('click', () => {
      stats = { date: '', todayKeys: 0, todayClicks: 0, peakWpm: 0, currentWpm: 0, breedSeconds: {} };
      localStorage.setItem(STORAGE_STATS_KEY, JSON.stringify(stats));
      renderDrawerBody();
    });
  } else if (activeTab === 'pomo') {
    body.innerHTML = `
      <div class="clack-row"><span>${pomoState.mode === 'work' ? '🍅 专注' : '☕ 休息'}</span><strong>${formatTime(pomoState.remainingSec)}</strong></div>
      <div class="clack-row"><button class="clack-btn primary" id="pomo-toggle">${pomoState.running ? '暂停' : '开始'}</button><button class="clack-btn" id="pomo-reset">重置</button></div>
      <div class="clack-row"><span>专注(分)</span><input type="number" id="pomo-work" min="1" max="120" value="${cfg.pomodoroWorkMin}"></div>
      <div class="clack-row"><span>喝水(分)</span><input type="number" id="water-min" min="0" max="240" value="${cfg.waterReminderMin}"></div>
    `;
    body.querySelector('#pomo-toggle')?.addEventListener('click', () => {
      setPomodoroRunning(!pomoState.running);
      renderDrawerBody();
    });
    body.querySelector('#pomo-reset')?.addEventListener('click', () => {
      resetPomodoro();
      renderDrawerBody();
    });
    body.querySelector('#pomo-work')?.addEventListener('change', (e) => void saveCfg({ pomodoroWorkMin: Math.max(1, Number(e.target.value) || 25) }));
    body.querySelector('#water-min')?.addEventListener('change', (e) => {
      const v = Math.max(0, Number(e.target.value) || 0);
      waterRemainingSec = v * 60;
      waterDeadlineMs = v > 0 ? Date.now() + v * 60_000 : null;
      void saveCfg({ waterReminderMin: v });
    });
  } else if (activeTab === 'look') {
    body.innerHTML = `
      <div class="clack-row"><span>键鼠配色主题</span><select id="k-theme"><option value="default" ${cfg.theme === 'default' ? 'selected' : ''}>经典米白</option><option value="retro" ${cfg.theme === 'retro' ? 'selected' : ''}>复古暖咖</option><option value="obsidian" ${cfg.theme === 'obsidian' ? 'selected' : ''}>暗夜黑曜</option><option value="sakura" ${cfg.theme === 'sakura' ? 'selected' : ''}>樱花粉</option><option value="matcha" ${cfg.theme === 'matcha' ? 'selected' : ''}>抹茶青</option><option value="glacier" ${cfg.theme === 'glacier' ? 'selected' : ''}>冰川蓝</option><option value="lavender" ${cfg.theme === 'lavender' ? 'selected' : ''}>薰衣草紫</option><option value="cyber" ${cfg.theme === 'cyber' ? 'selected' : ''}>赛博霓虹</option></select></div>
      <div class="clack-row"><span>WPM 火焰</span><input type="checkbox" id="k-wpm" ${cfg.wpmEffectsEnabled ? 'checked' : ''}></div>
      <div class="clack-row"><span>音乐律动</span><input type="checkbox" id="k-music" ${cfg.musicBounceEnabled ? 'checked' : ''}></div>
      <div class="clack-row"><span>点头幅度</span><select id="k-nod-scale"><option value="0.5" ${Math.abs(Number(cfg.musicNodScale ?? 1) - 0.5) < 0.05 ? 'selected' : ''}>微弱（轻柔）</option><option value="1" ${Math.abs(Number(cfg.musicNodScale ?? 1) - 1) < 0.05 ? 'selected' : ''}>柔和（默认）</option><option value="1.5" ${Math.abs(Number(cfg.musicNodScale ?? 1) - 1.5) < 0.05 ? 'selected' : ''}>适中</option><option value="2" ${Math.abs(Number(cfg.musicNodScale ?? 1) - 2) < 0.05 ? 'selected' : ''}>活泼</option><option value="2.5" ${Math.abs(Number(cfg.musicNodScale ?? 1) - 2.5) < 0.05 ? 'selected' : ''}>摇滚（大幅度）</option></select></div>
      <div class="clack-row"><span>彩蛋</span><button class="clack-btn primary" id="k-fish">喂小鱼干</button></div>
    `;
    const bindChk = (sel, key) => body.querySelector(sel)?.addEventListener('change', (e) => void saveCfg({ [key]: e.target.checked }));
    bindChk('#k-wpm', 'wpmEffectsEnabled');
    bindChk('#k-music', 'musicBounceEnabled');
    body.querySelector('#k-nod-scale')?.addEventListener('change', (e) => void saveCfg({ musicNodScale: Number(e.target.value) || 1.0 }));
    body.querySelector('#k-theme')?.addEventListener('change', (e) => void saveCfg({ theme: e.target.value }));
    body.querySelector('#k-fish')?.addEventListener('click', () => triggerFeedFish());
  } else {
    body.innerHTML = `
      <div class="clack-row"><span>自定义按键音</span><input type="file" id="c-audio" accept="audio/*" style="max-width:120px"></div>
      <div class="clack-row"><span>猫咪 JSON</span><input type="file" id="c-breed" accept=".json" style="max-width:120px"></div>
    `;
  }
}

function drawOverlayLoop(fxCanvas) {
  const ctx = fxCanvas.getContext('2d');
  if (!ctx) return;
  let canvasDirty = true;
  let idleTimer = 0;
  let rafId = 0;

  const render = () => {
    rafId = 0;
    idleTimer = 0;
    const now = performance.now();
    const dt = Math.min(0.05, Math.max(0.004, (now - lastNodAt) / 1000));
    lastNodAt = now;
    smoothPeak = smoothPeak * 0.72 + (music.audioPeak || 0) * 0.28;

    const musicActive = !!cfg.musicBounceEnabled && !!music.running && (!!music.isPlaying || smoothPeak > 0.02);
    const hasBeat = !!music.beat;
    if (musicActive) {
      if (hasBeat) {
        nodImpulse = Math.max(nodImpulse, 0.55 + Math.min(0.25, smoothPeak * 0.4));
      }
      nodImpulse *= Math.exp(-6.5 * dt);
      const groove = music.isPlaying
        ? Math.pow(Math.max(0, Math.sin(now * 0.0052)), 2) * (0.35 + Math.min(0.45, smoothPeak * 1.1))
        : 0;
      const targetNod = Math.min(0.95, Math.max(groove, nodImpulse * 0.72 + smoothPeak * 0.42));
      const targetSway = music.isPlaying
        ? Math.sin(now * 0.0026) * (0.38 + Math.min(0.42, smoothPeak * 0.85))
        : 0;
      nodVal += (targetNod - nodVal) * Math.min(1, dt * 8.5);
      nodSway += (targetSway - nodSway) * Math.min(1, dt * 6.0);
    } else {
      nodImpulse *= Math.exp(-8 * dt);
      nodVal += (0 - nodVal) * Math.min(1, dt * 7);
      nodSway += (0 - nodSway) * Math.min(1, dt * 6);
    }

    const nodScale = Math.max(0.2, Math.min(2.5, Number(cfg.musicNodScale ?? 1.0) || 1.0));
    const nodActive = nodVal > 0.006 || Math.abs(nodSway) > 0.006;
    const rageActive = !!cfg.wpmEffectsEnabled && (stats.currentWpm || 0) >= cfg.rageThresholdWpm;

    if (!rageActive && !musicActive && !nodActive && particles.length === 0 && comboNotices.length === 0) {
      window.__CLACK_MUSIC_NOD__ = null;
      if (canvasDirty) {
        ctx.clearRect(0, 0, 564, 480);
        canvasDirty = false;
      }
      idleTimer = setTimeout(render, 350);
      return;
    }

    canvasDirty = true;
    ctx.clearRect(0, 0, 564, 480);
    window.__CLACK_MUSIC_NOD__ = nodActive
      ? {
          active: true,
          y: nodVal * 4.5 * nodScale,
          pitch: (nodVal * 0.11 - 0.015 * Math.min(1, nodVal)) * nodScale,
          breath: nodVal * 1.9 * nodScale,
          trunkY: nodVal * 1.2 * nodScale,
          tilt: nodSway * 1.3 * nodScale,
          ear: nodVal * 2.1 * nodScale,
        }
      : null;

    // WPM Rage mode aura
    if (rageActive) {
      ctx.save();
      ctx.font = '700 18px "Segoe UI", sans-serif';
      const pulse = Math.sin(now / 120) * 4;
      ctx.fillText('🔥', 150, 160 + pulse);
      ctx.fillText('🔥', 292, 160 - pulse);
      ctx.fillStyle = '#faf9f6';
      ctx.strokeStyle = '#19171b';
      ctx.lineWidth = 3;
      ctx.font = '800 12px "Segoe UI", sans-serif';
      ctx.strokeText(`${stats.currentWpm} WPM 狂暴模式!`, 182, 74);
      ctx.fillText(`${stats.currentWpm} WPM 狂暴模式!`, 182, 74);
      ctx.restore();
    }

    // Music notes on real beat or rhythmic pulse
    if (cfg.showMusicNotes !== false && (hasBeat || (music.isPlaying && Math.random() < 0.035))) {
      particles.push({
        x: 175 + Math.random() * 110,
        y: 120,
        vx: (Math.random() - 0.5) * 0.7,
        vy: -1.0,
        text: Math.random() > 0.5 ? '♪' : '♫',
        life: 1.0,
      });
    }
    if (hasBeat) music.beat = false;

    for (let i = particles.length - 1; i >= 0; i--) {
      const pt = particles[i];
      pt.x += pt.vx;
      pt.y += pt.vy;
      pt.life -= 0.018;
      if (pt.life <= 0) {
        particles.splice(i, 1);
        continue;
      }
      ctx.save();
      ctx.globalAlpha = pt.life;
      ctx.font = '16px "Segoe UI Emoji", sans-serif';
      ctx.fillText(pt.text, pt.x, pt.y);
      ctx.restore();
    }

    for (let i = comboNotices.length - 1; i >= 0; i--) {
      const c = comboNotices[i];
      c.y -= 0.7;
      c.life -= 0.02;
      if (c.life <= 0) {
        comboNotices.splice(i, 1);
        continue;
      }
      ctx.save();
      ctx.globalAlpha = c.life;
      ctx.fillStyle = '#faf9f6';
      ctx.strokeStyle = '#19171b';
      ctx.lineWidth = 3;
      ctx.font = '800 13px "Segoe UI", sans-serif';
      ctx.strokeText(c.text, c.x - 24, c.y);
      ctx.fillText(c.text, c.x - 24, c.y);
      ctx.restore();
    }

    rafId = requestAnimationFrame(render);
  };

  wakeOverlayLoop = () => {
    if (rafId) return;
    if (idleTimer) {
      clearTimeout(idleTimer);
      idleTimer = 0;
    }
    rafId = requestAnimationFrame(render);
  };

  rafId = requestAnimationFrame(render);
}

async function initEnhancements() {
  if (isTauri) {
    cfg = { ...DEFAULT_CFG, ...(await invokeCmd('get_enhancements_config')) };
    stats = (await invokeCmd('get_daily_stats')) || stats;
  } else {
    cfg = loadLocalCfg();
    try {
      const raw = localStorage.getItem(STORAGE_STATS_KEY);
      if (raw) stats = { ...stats, ...JSON.parse(raw) };
    } catch {
      // ignore
    }
  }

  pomoState.remainingSec = cfg.pomodoroWorkMin * 60;
  waterRemainingSec = cfg.waterReminderMin * 60;
  waterDeadlineMs = cfg.waterReminderMin > 0 ? Date.now() + cfg.waterReminderMin * 60_000 : null;

  const fxCanvas = document.createElement('canvas');
  fxCanvas.width = 564;
  fxCanvas.height = 480;
  fxCanvas.className = 'clack-fx-canvas';
  document.body.appendChild(fxCanvas);

  const musicBar = document.createElement('div');
  musicBar.id = 'clack-music-bar';
  musicBar.className = 'clack-music-bar';
  musicBar.title = '滚轮调节系统音量 · 封面单击播停 / 滚轮切歌';
  musicBar.innerHTML = `
    <div class="clack-music-cover" id="clack-music-cover" title="单击播放/暂停 · 滚轮切歌">♪</div>
    <div class="clack-music-meta">
      <span class="clack-music-text" id="clack-music-text">酷狗音乐</span>
      <span class="clack-music-sub" id="clack-music-sub">等待播放</span>
      <div class="clack-music-prog" id="clack-music-prog" title="点击跳转播放进度"><div class="clack-music-prog-fill" id="clack-music-prog-fill"></div></div>
    </div>
    <div class="clack-music-wave" id="clack-music-wave">
      <div class="clack-music-wave-bar"></div><div class="clack-music-wave-bar"></div><div class="clack-music-wave-bar"></div><div class="clack-music-wave-bar"></div><div class="clack-music-wave-bar"></div><div class="clack-music-wave-bar"></div><div class="clack-music-wave-bar"></div>
    </div>
    <span class="clack-music-btns">
      <button class="clack-mbtn" id="m-prev" title="上一首">⏮</button>
      <button class="clack-mbtn" id="m-play" title="播放/暂停">⏯</button>
      <button class="clack-mbtn" id="m-next" title="下一首">⏭</button>
    </span>
  `;
  document.body.appendChild(musicBar);
  barWaveBars = Array.from(musicBar.querySelectorAll('.clack-music-wave-bar'));

  const floatLyrics = document.createElement('div');
  floatLyrics.id = 'clack-float-lyrics';
  floatLyrics.className = 'clack-float-lyrics theme-dark';
  floatLyrics.innerHTML = '<div class="clack-float-list" id="clack-float-list"></div>';
  document.body.appendChild(floatLyrics);

  const barCover = document.getElementById('clack-music-cover');
  barCover?.addEventListener('click', (e) => {
    e.stopPropagation();
    void invokeCmd('media_control', { action: 'play_pause' });
  });
  barCover?.addEventListener(
    'wheel',
    (e) => {
      e.preventDefault();
      e.stopPropagation();
      const now = Date.now();
      if (now - lastBarCoverWheelAt < 260) return;
      lastBarCoverWheelAt = now;
      void invokeCmd('media_control', { action: e.deltaY < 0 ? 'prev' : 'next' });
    },
    { passive: false },
  );

  musicBar.addEventListener(
    'wheel',
    (e) => {
      e.preventDefault();
      const delta = e.deltaY < 0 ? 0.05 : -0.05;
      const nextVol = Math.max(0, Math.min(1, (music.volume ?? 1) + delta));
      music.volume = nextVol;
      if (nextVol > 0) music.muted = false;
      volLockUntil = Date.now() + 300;
      void invokeCmd('set_master_volume', { volume: nextVol });
      showToast(`🔊 音量 ${Math.round(nextVol * 100)}%`);
    },
    { passive: false },
  );

  document.getElementById('clack-music-prog')?.addEventListener('click', (e) => {
    e.stopPropagation();
    if (!music.durationMs) return;
    if (music.canSeek === false) {
      showToast(`当前播放器（${music.source || '媒体'}）未开放系统进度跳转`);
      return;
    }
    const rect = e.currentTarget.getBoundingClientRect();
    const ratio = Math.max(0, Math.min(1, (e.clientX - rect.left) / Math.max(1, rect.width)));
    const targetMs = Math.round(ratio * music.durationMs);
    posAnchorMs = targetMs;
    posAnchorAt = performance.now();
    music.positionMs = targetMs;
    void invokeCmd('media_seek', { positionMs: targetMs });
    updateMusicBar();
  });
  document.getElementById('m-prev')?.addEventListener('click', () => void invokeCmd('media_control', { action: 'prev' }));
  document.getElementById('m-play')?.addEventListener('click', () => void invokeCmd('media_control', { action: 'play_pause' }));
  document.getElementById('m-next')?.addEventListener('click', () => void invokeCmd('media_control', { action: 'next' }));

  const hud = document.createElement('div');
  hud.id = 'clack-hud';
  hud.className = 'u208 theme-dark';
  hud.innerHTML =
    '<div class="u208-dk" role="toolbar" aria-label="桌宠快捷栏"></div><div class="u208-tip" aria-hidden="true"></div>';
  document.body.appendChild(hud);
  hud.addEventListener('mousedown', (e) => e.preventDefault());

  let hudTimePage = 'pomo';
  let lastHudFlipAt = 0;

  const dockCtrl = initHudDock(hud, [
    {
      id: 'hud-pomo-pill',
      label: '番茄钟',
      ariaLabel: '番茄钟、计时器与当前时间',
      title: '点击开始/暂停番茄钟 · 滚轮切换计时器/当前时间',
      html: `<span class="hud-flip-track"><span class="hud-flip-page" id="hud-pomo-time">${formatTime(pomoState.remainingSec)}</span><span class="hud-flip-page is-inactive" id="hud-stopwatch-time">${formatTime(getStopwatchDisplaySec())}</span><span class="hud-flip-page is-inactive" id="hud-clock-time">${formatClock()}</span></span>`,
    },
    {
      id: 'hud-music-btn',
      label: '音乐',
      ariaLabel: '打开音乐面板',
      markRunning: true,
      html: '音乐',
    },
    {
      id: 'hud-chat-btn',
      label: '对话',
      ariaLabel: '打开 AI 对话面板',
      markRunning: true,
      html: '对话',
    },
    {
      id: 'hud-todo-btn',
      label: '待办',
      ariaLabel: '打开待办清单',
      markRunning: true,
      html: '待办',
    },
    {
      id: 'hud-panel-btn',
      label: '面板',
      ariaLabel: '打开控制面板',
      markRunning: true,
      html: '面板',
    },
  ]);

  const speechBubble = document.createElement('div');
  speechBubble.id = 'clack-speech-bubble';
  speechBubble.className = 'clack-speech-bubble side-left';
  speechBubble.innerHTML = '<div class="clack-speech-text" id="clack-speech-text"></div>';
  document.body.appendChild(speechBubble);

  const toast = document.createElement('div');
  toast.id = 'clack-toast';
  toast.className = 'clack-toast';
  document.body.appendChild(toast);

  const drawer = document.createElement('div');
  drawer.id = 'clack-drawer';
  drawer.className = 'clack-drawer';
  drawer.innerHTML = `
    <div class="clack-drawer-head">
      <strong>MeowKeys 控制面板</strong>
      <button class="clack-btn" id="drawer-close">关闭</button>
    </div>
    <div class="clack-drawer-tabs">
      <button class="clack-tab active" data-etab="stats">统计</button>
      <button class="clack-tab" data-etab="pomo">番茄</button>
      <button class="clack-tab" data-etab="look">主题</button>
      <button class="clack-tab" data-etab="custom">自定义</button>
    </div>
    <div class="clack-drawer-body" id="clack-drawer-body"></div>
  `;
  document.body.appendChild(drawer);

  document.getElementById('hud-music-btn')?.addEventListener('click', () => {
    if (isTauri) {
      void invokeCmd('open_music_panel');
    } else {
      activeTab = 'look';
      void setDrawerOpen(!drawerOpen);
    }
  });
  document.getElementById('hud-chat-btn')?.addEventListener('click', () => {
    if (isTauri) {
      void invokeCmd('open_chat_panel');
    } else {
      showToast('请在桌面端打开 AI 对话面板');
    }
  });
  document.getElementById('hud-todo-btn')?.addEventListener('click', () => {
    if (isTauri) {
      void invokeCmd('open_todo_panel');
    } else {
      showToast('请在桌面端打开待办清单');
    }
  });
  document.getElementById('hud-panel-btn')?.addEventListener('click', () => {
    if (isTauri) {
      void invokeCmd('open_enhancements_panel');
    } else {
      void setDrawerOpen(!drawerOpen);
    }
  });
  const HUD_TIME_PAGES = ['pomo', 'stopwatch', 'clock'];
  const HUD_PAGE_IDS = {
    pomo: 'hud-pomo-time',
    stopwatch: 'hud-stopwatch-time',
    clock: 'hud-clock-time',
  };
  const HUD_PAGE_TITLES = {
    pomo: '点击开始/暂停番茄钟 · 滚轮切换计时器/当前时间',
    stopwatch: '点击开始/暂停计时器 · 双击归零 · 滚轮切换',
    clock: '当前时间 · 滚轮切换番茄钟/计时器',
  };
  const pomoPill = document.getElementById('hud-pomo-pill');
  pomoPill?.addEventListener(
    'wheel',
    (e) => {
      e.preventDefault();
      e.stopPropagation();
      if (!e.deltaY) return;
      const now = Date.now();
      if (now - lastHudFlipAt < 180) return;
      lastHudFlipAt = now;
      const dir = e.deltaY > 0 ? 1 : -1;
      const prevPage = hudTimePage;
      const idx = HUD_TIME_PAGES.indexOf(prevPage);
      hudTimePage = HUD_TIME_PAGES[(idx + dir + HUD_TIME_PAGES.length) % HUD_TIME_PAGES.length];
      const outgoing = document.getElementById(HUD_PAGE_IDS[prevPage]);
      const incoming = document.getElementById(HUD_PAGE_IDS[hudTimePage]);
      outgoing?.classList.add('is-inactive');
      incoming?.classList.remove('is-inactive');
      if (!window.matchMedia('(prefers-reduced-motion: reduce)').matches) {
        outgoing?.animate(
          [
            { transform: 'translateY(0)', opacity: 1 },
            { transform: `translateY(${-dir * 100}%)`, opacity: 0 },
          ],
          { duration: 240, easing: 'cubic-bezier(0.22, 1, 0.36, 1)' },
        );
        incoming?.animate(
          [
            { transform: `translateY(${dir * 100}%)`, opacity: 0 },
            { transform: 'translateY(0)', opacity: 1 },
          ],
          { duration: 240, easing: 'cubic-bezier(0.22, 1, 0.36, 1)' },
        );
      }
      pomoPill.title = HUD_PAGE_TITLES[hudTimePage];
      dockCtrl.refreshTip();
    },
    { passive: false },
  );
  pomoPill?.addEventListener('click', () => {
    if (hudTimePage === 'pomo') {
      setPomodoroRunning(!pomoState.running);
    } else if (hudTimePage === 'stopwatch') {
      setStopwatchRunning(!stopwatchState.running);
    }
  });
  pomoPill?.addEventListener('dblclick', (e) => {
    if (hudTimePage === 'stopwatch') {
      e.stopPropagation();
      resetStopwatch();
    }
  });
  document.getElementById('drawer-close')?.addEventListener('click', () => {
    void setDrawerOpen(false);
  });
  drawer.querySelectorAll('[data-etab]').forEach((btn) => {
    btn.addEventListener('click', () => {
      activeTab = btn.dataset.etab;
      drawer.querySelectorAll('[data-etab]').forEach((b) => b.classList.toggle('active', b === btn));
      renderDrawerBody();
    });
  });

  const isPointInCatArea = (clientX, clientY) => {
    const s = Number(window.__CLACK_LIVE__?.settings?.scale) || 1;
    const left = 240 + (140 - 240) * s;
    const right = 240 + (340 - 240) * s;
    const top = 210 + (75 - 210) * s;
    const bottom = 210 + (340 - 210) * s;
    return clientX >= left && clientX <= right && clientY >= top && clientY <= bottom;
  };

  document.addEventListener('click', (e) => {
    if (e.target.closest('#clack-hud, #clack-music-bar, #clack-drawer, #clack-speech-bubble, #clack-toast')) return;
    if (isPointInCatArea(e.clientX, e.clientY)) {
      window.clearTimeout(pendingCatClickTimer);
      if (e.detail > 1) return;
      pendingCatClickTimer = window.setTimeout(() => {
        pendingCatClickTimer = 0;
        void playCatMeow();
      }, 280);
    }
  });

  document.addEventListener('dblclick', (e) => {
    window.clearTimeout(pendingCatClickTimer);
    pendingCatClickTimer = 0;
    if (e.target.closest('#clack-hud, #clack-music-bar, #clack-drawer')) return;
    if (isPointInCatArea(e.clientX, e.clientY)) {
      if (isTauri) {
        void invokeCmd('open_chat_panel');
      } else {
        showToast('双击小猫打开 AI 对话');
      }
    }
  });

  let musicBarTimer = 0;
  const syncMusicBarTimer = () => {
    const active = Boolean(music.running && music.isPlaying);
    if (active && !musicBarTimer) {
      musicBarTimer = setInterval(() => {
        if (music.running && music.isPlaying) updateMusicBar();
      }, 100);
    } else if (!active && musicBarTimer) {
      clearInterval(musicBarTimer);
      musicBarTimer = 0;
    }
  };

  setInterval(() => {
    if (pomoState.running) {
      pomoState.remainingSec = Math.max(0, Math.ceil(((pomoState.deadlineMs ?? Date.now()) - Date.now()) / 1000));
      if (pomoState.remainingSec === 0) {
        if (pomoState.mode === 'work') {
          pomoState.mode = 'break';
          pomoState.remainingSec = cfg.pomodoroBreakMin * 60;
          pomoState.deadlineMs = Date.now() + pomoState.remainingSec * 1000;
          playChime(CHIME_PRESETS.workDone);
          showToast(`🎉 专注结束！进入 ${cfg.pomodoroBreakMin} 分钟休息~`);
          void showProactiveBubble([
            '专注时间到啦！辛苦喵~',
            `休息 ${cfg.pomodoroBreakMin} 分钟，起来喝口水吧！`,
          ]);
          emitIslandAlert({
            icon: '🎉',
            title: '专注时间到！',
            subtitle: `进入 ${cfg.pomodoroBreakMin} 分钟休息，起来活动一下吧`,
            accent: 'green',
            durationMs: 7000,
          });
        } else {
          pomoState.mode = 'work';
          pomoState.remainingSec = cfg.pomodoroWorkMin * 60;
          pomoState.deadlineMs = Date.now() + pomoState.remainingSec * 1000;
          playChime(CHIME_PRESETS.breakDone);
          showToast(`💪 休息结束，开始新一轮 ${cfg.pomodoroWorkMin} 分钟专注！`);
          void showProactiveBubble([
            '休息结束啦~',
            `新一轮 ${cfg.pomodoroWorkMin} 分钟专注开始！`,
          ]);
          emitIslandAlert({
            icon: '🍅',
            title: '休息结束 · 开始专注',
            subtitle: `新一轮 ${cfg.pomodoroWorkMin} 分钟专注已启动`,
            accent: 'orange',
            durationMs: 6500,
          });
        }
      }
    }
    if (cfg.waterReminderMin > 0) {
      waterRemainingSec = Math.max(0, Math.ceil(((waterDeadlineMs ?? Date.now()) - Date.now()) / 1000));
      if (waterRemainingSec === 0) {
        waterRemainingSec = cfg.waterReminderMin * 60;
        waterDeadlineMs = Date.now() + waterRemainingSec * 1000;
        playBeep(660, 0.2);
        showToast('💧 该喝水啦！活动一下脖子~');
      }
    } else {
      waterRemainingSec = 0;
      waterDeadlineMs = null;
    }
    if (cfg.proactiveBubbleEnabled) {
      bubbleElapsedSec += 1;
      const intervalSec = Math.max(1, Number(cfg.proactiveBubbleIntervalMin) || 10) * 60;
      if ((!bubbleFirstShown && bubbleElapsedSec >= 90) || bubbleElapsedSec >= intervalSec) {
        bubbleFirstShown = true;
        bubbleElapsedSec = 0;
        void showProactiveBubble();
      }
    }
    if (stopwatchState.running) {
      if (stopwatchState.mode === 'countdown') {
        const rem = getCountdownRemainingSec();
        stopwatchState.countdownRemainingSec = rem;
        if (rem === 0) {
          stopwatchState.running = false;
          stopwatchState.deadlineMs = null;
          stopwatchState.countdownRemainingSec = stopwatchState.countdownTotalSec;
          playChime(CHIME_PRESETS.workDone);
          showToast('⏱️ 倒计时结束啦！');
          emitIslandAlert({
            icon: '⏱️',
            title: '倒计时结束！',
            subtitle: '设定的倒计时已经到时间啦',
            accent: 'orange',
            durationMs: 6500,
          });
        }
      }
      broadcastStopwatchState();
    }
    const pomoTimeEl = document.getElementById('hud-pomo-time');
    if (pomoTimeEl) pomoTimeEl.textContent = formatTime(pomoState.remainingSec);
    syncHudStopwatchText();
    const clockTimeEl = document.getElementById('hud-clock-time');
    if (clockTimeEl) clockTimeEl.textContent = formatClock();
    if (pomoState.running) broadcastPomoState();
    if (drawerOpen && (activeTab === 'stats' || activeTab === 'pomo')) {
      renderDrawerBody();
    }
  }, 1000);

  if (isTauri) {
    await listenEvt('pet-input', handleInputFrame);
    await listenEvt('pet-stats', (next) => {
      stats = next || stats;
    });
    await listenEvt('pet-music', (next) => {
      if (!next) return;
      const key = `${next.title || ''}::${next.artist || ''}`;
      const prevKey = currentTrackKey;
      const keyChanged = key !== prevKey;
      if (next.coverDataUrl && next.title) {
        putBounded(coverByKey, key, next.coverDataUrl, 4);
      }
      const coverDataUrl = !next.running ? null : next.coverDataUrl || coverByKey.get(key) || null;
      const keepVol = Date.now() < volLockUntil;
      const volume = keepVol ? music.volume : next.volume;
      const muted = keepVol ? music.muted : next.muted;
      updatePosAnchor(next, keyChanged);
      music = { ...next, coverDataUrl, volume, muted };
      if (!next.running) {
        currentTrackKey = '';
        currentLrcLines = [];
        renderedLrcSig = '';
        activeLrcIdx = -1;
      } else if (keyChanged && next.title) {
        void fetchLyricsForTrack(next.title, next.artist);
      }
      updateMusicBar();
      syncMusicBarTimer();
      if (music.running && music.isPlaying) wakeOverlayLoop?.();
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
        updateMusicBar();
      }
    });
    await listenEvt('pet-lyrics', (payload) => {
      if (!payload || !payload.key) return;
      const parsed = parseLrc(payload.lrc || '');
      putBounded(lrcCache, payload.key, parsed, 12);
      if (payload.key === currentTrackKey) {
        currentLrcLines = parsed;
        updateMusicBar();
      }
    });

    const initMusic = await invokeCmd('get_music_state');
    if (initMusic) {
      updatePosAnchor(initMusic, true);
      music = initMusic;
      if (initMusic.title && initMusic.coverDataUrl) {
        putBounded(coverByKey, `${initMusic.title}::${initMusic.artist || ''}`, initMusic.coverDataUrl, 4);
      }
    }
    if (music.title) void fetchLyricsForTrack(music.title, music.artist);
    updateMusicBar();
    await listenEvt('pet-bg-luma', (luma) => {
      if (typeof luma !== 'number') return;
      if (luma > 0.52) lastBgIsLight = true;
      else if (luma < 0.46) lastBgIsLight = false;
      updateMusicBar();
    });
    await listenEvt('pet-enhancements', (next) => {
      if (Number(next?.waterReminderMin) !== Number(cfg.waterReminderMin)) {
        waterRemainingSec = Math.max(0, Number(next?.waterReminderMin) || 0) * 60;
        waterDeadlineMs = waterRemainingSec > 0 ? Date.now() + waterRemainingSec * 1000 : null;
      }
      cfg = { ...DEFAULT_CFG, ...next };
      applyCanvasTheme();
      updateMusicBar();
      repositionVisibleBubble();
    });
    await listenEvt('pet-enhancement-action', (act) => {
      if (act === 'feed_fish') triggerFeedFish();
      else if (act === 'proactive_bubble') void showProactiveBubble();
    });
    await listenEvt('pet-update-available', (info) => {
      if (!info?.available || !info.version) return;
      void showProactiveBubble([`发现新版本 v${info.version} 喵~`, '打开控制面板 → 设置，最下方可一键更新！']);
    });
    await listenEvt('pet-screen-side', (side) => {
      if (side === 'left' || side === 'right') {
        petBubbleSide = side;
        repositionVisibleBubble();
      }
    });
    await listenEvt('pet-settings', () => {
      repositionVisibleBubble();
    });
    await listenEvt('pet-pomo-cmd', (cmd) => {
      if (cmd === 'toggle') {
        setPomodoroRunning(!pomoState.running);
      } else if (cmd === 'reset') {
        resetPomodoro();
      }
    });
    await listenEvt('pet-stopwatch-cmd', (cmd) => {
      if (cmd === 'toggle') {
        setStopwatchRunning(!stopwatchState.running);
      } else if (cmd === 'reset') {
        resetStopwatch();
      } else if (cmd === 'lap') {
        addStopwatchLap();
      } else if (cmd && typeof cmd === 'object') {
        if (cmd.action === 'mode') setTimerMode(cmd.mode);
        else if (cmd.action === 'set_countdown') setCountdownMinutes(cmd.minutes);
      }
    });
    await listenEvt('pet-pomo-sync-req', () => {
      broadcastPomoState();
      broadcastStopwatchState();
    });
    await listenEvt('pet-custom-audio', async (payload) => {
      if (!payload) {
        customSoundActive = false;
        customAudioBuffer = null;
        showToast('已恢复默认按键音');
        return;
      }
      try {
        const res = await fetch(payload.dataUrl);
        const arr = await res.arrayBuffer();
        const Ctx = window.AudioContext || window.webkitAudioContext;
        customAudioCtx ||= new Ctx();
        customAudioBuffer = await customAudioCtx.decodeAudioData(arr);
        customSoundActive = true;
        showToast(`🔊 已启用自定义按键音: ${payload.name}`);
      } catch {
        showToast('❌ 音频解码失败');
      }
    });
  } else {
    window.addEventListener('keydown', (e) => {
      if (e.repeat) return;
      stats.todayKeys += 1;
      if (e.ctrlKey && e.code === 'KeyS') triggerCombo('💾 已保存!');
      if (e.ctrlKey && e.code === 'KeyZ') triggerCombo('↩️ 撤回!');
      if (customSoundActive) playCustomSound();
    });
    window.addEventListener('mousedown', () => {
      stats.todayClicks += 1;
    });
  }

  const waitCanvas = setInterval(() => {
    const c = document.querySelector('#app canvas:not(.clack-fx-canvas)');
    if (c) {
      clearInterval(waitCanvas);
      applyCanvasTheme();
    }
  }, 100);

  drawOverlayLoop(fxCanvas);
}

if (document.readyState === 'loading') {
  document.addEventListener('DOMContentLoaded', () => void initEnhancements());
} else {
  void initEnhancements();
}

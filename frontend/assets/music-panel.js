import { createDial } from './music-dial.js';
import { applyAccentFromCover } from './music-theme.js';
import { isTauri, invokeCmd, listenEvt, putBounded, parseLrc } from './shared.js';

const SVG_PLAY =
  '<svg width="16" height="16" viewBox="0 0 16 16" fill="currentColor"><path d="M4 2.8a.6.6 0 0 1 .9-.52l8.4 5.2a.6.6 0 0 1 0 1.04l-8.4 5.2A.6.6 0 0 1 4 13.2V2.8z"/></svg>';
const SVG_PAUSE =
  '<svg width="15" height="15" viewBox="0 0 16 16" fill="currentColor"><rect x="3.5" y="2.5" width="3" height="11" rx="1"/><rect x="9.5" y="2.5" width="3" height="11" rx="1"/></svg>';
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

const lrcCache = new Map();
const coverByKey = new Map();
let currentTrackKey = '';
let currentLrc = [];
let lrcSourceLabel = '';
let posAnchorMs = 0;
let posAnchorAt = performance.now();
let lastRenderedCover = undefined;
let syncVolume, syncOpacity;
let lastRenderedPlaying = undefined;
let lastWheelAt = 0;
let volLockUntil = 0;
let isSeeking = false;
let seekPreviewMs = 0;
let seekNoticeTimer = 0;
let seekNoticeText = '';
let waveBars = [];
let enhCfg = { showTopMusicBar: true, showLyrics: true, musicBounceEnabled: true, musicNodScale: 1.0, musicBarOpacity: 0.58 };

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

function fmtMs(ms) {
  const s = Math.floor((ms || 0) / 1000);
  return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, '0')}`;
}

async function loadLyrics(title, artist) {
  const key = `${title}::${artist}`;
  currentTrackKey = key;
  currentLrc = [];
  lrcSourceLabel = '';
  if (!title) return;

  if (lrcCache.has(key)) {
    const cached = lrcCache.get(key);
    currentLrc = cached?.lines || [];
    lrcSourceLabel = cached?.source || '';
    return;
  }

  if (isTauri) {
    const payload = await invokeCmd('get_current_lyrics');
    if (payload && payload.key === key && payload.lrc) {
      const parsed = parseLrc(payload.lrc);
      putBounded(lrcCache, key, { lines: parsed, source: payload.source || '' }, 12);
      if (currentTrackKey === key) {
        currentLrc = parsed;
        lrcSourceLabel = payload.source || '';
        renderUI();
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
    putBounded(lrcCache, key, { lines: parsed, source: parsed.length > 0 ? 'LRCLIB' : '' }, 12);
    if (currentTrackKey === key) {
      currentLrc = parsed;
      lrcSourceLabel = parsed.length > 0 ? 'LRCLIB' : '';
    }
  } catch {
    putBounded(lrcCache, key, { lines: [], source: '' }, 12);
  }
}

let displayedLyrics = null;
let displayedIndex = -1;

function renderLyrics() {
  const track = document.getElementById('lrc-track');
  if (!track) return;
  const waiting = !music.running || !music.title;
  const lines = waiting || !currentLrc.length ? null : currentLrc;
  const source = lines || (waiting ? 'waiting' : currentTrackKey);
  const changed = displayedLyrics !== source;
  let idx = 0;
  if (lines) {
    const seconds = (isSeeking ? seekPreviewMs : getLivePositionMs()) / 1000;
    while (idx + 1 < lines.length && lines[idx + 1].time <= seconds) idx++;
  }
  if (!changed && idx === displayedIndex) return;

  // Animate a normal step only. A seek or track change should land immediately.
  const scroll = !changed && !isSeeking && idx === displayedIndex + 1;
  track.classList.toggle('scrolling', scroll);
  if (changed) {
    const texts = lines ? lines.map(line => line.text)
      : waiting ? ['♪ 等待音乐软件播放'] : ['♪ ' + music.title, music.artist || ''];
    track.replaceChildren(...texts.map(text => {
      const row = document.createElement('div');
      row.className = 'af-lrc-row';
      const label = document.createElement('span');
      label.textContent = text;
      row.append(label);
      return row;
    }));
    displayedLyrics = source;
  } else {
    track.children[displayedIndex].classList.remove('active');
  }
  track.children[idx].classList.add('active');
  // The track itself is one row high, so resizing keeps the active line centered.
  track.style.transform = 'translateY(-' + (50 + idx * 100) + '%)';
  displayedIndex = idx;
}

function renderUI() {
  const titleEl = document.getElementById('af-title');
  const subEl = document.getElementById('af-sub');
  const srcEl = document.getElementById('af-source');
  const coverImg = document.getElementById('af-cover-img');
  const coverGlyph = document.getElementById('af-cover-glyph');
  const coverHint = document.getElementById('af-cover-hint');
  const ambientBg = document.getElementById('af-ambient');
  const seekFill = document.getElementById('seek-fill');
  const seekThumb = document.getElementById('seek-thumb');
  const tPos = document.getElementById('t-pos');
  const tDur = document.getElementById('t-dur');
  const sessSel = document.getElementById('sess-select');

  applyAccentFromCover(music.coverDataUrl);

  if (titleEl) titleEl.textContent = music.title || (music.running ? '等待播放' : '未检测到音乐软件');
  if (subEl) {
    subEl.textContent = music.artist
      ? `${music.artist}${music.album ? ` · ${music.album}` : ''}`
      : '请打开音乐软件（如酷狗、网易云、QQ音乐）';
  }
  if (srcEl) {
    if (seekNoticeText) {
      srcEl.textContent = seekNoticeText;
    } else {
      const parts = [];
      if (music.source) parts.push(`来源：${music.source}`);
      if (lrcSourceLabel) parts.push(`歌词：${lrcSourceLabel}`);
      srcEl.textContent = parts.join(' · ') || '等待媒体连接';
    }
  }
  const curCover = music.coverDataUrl || '';
  if (curCover !== lastRenderedCover) {
    lastRenderedCover = curCover;
    if (coverImg && coverGlyph) {
      if (curCover) {
        coverImg.src = curCover;
        coverImg.style.display = 'block';
        coverGlyph.style.display = 'none';
        if (ambientBg) ambientBg.style.backgroundImage = `url("${curCover}")`;
      } else {
        coverImg.removeAttribute('src');
        coverImg.style.display = 'none';
        coverGlyph.style.display = 'block';
        if (ambientBg) ambientBg.style.backgroundImage = 'none';
      }
    }
  }
  if (coverHint && Boolean(music.isPlaying) !== lastRenderedPlaying) {
    lastRenderedPlaying = Boolean(music.isPlaying);
    coverHint.innerHTML = music.isPlaying ? SVG_PAUSE : SVG_PLAY;
  }
  const livePos = isSeeking ? seekPreviewMs : getLivePositionMs();
  const pct = music.durationMs > 0 ? Math.min(100, (livePos / music.durationMs) * 100) : 0;
  if (seekFill) seekFill.style.width = `${pct.toFixed(1)}%`;
  if (seekThumb) seekThumb.style.left = `${pct.toFixed(1)}%`;
  if (tPos) tPos.textContent = fmtMs(livePos);
  if (tDur) tDur.textContent = fmtMs(music.durationMs);

  const vPct = Math.round((music.volume ?? 1) * 100);
  syncVolume(vPct, Boolean(music.muted));
  const opacityPct = Math.round(Math.max(0.2, Math.min(0.9, Number(enhCfg.musicBarOpacity ?? 0.58))) * 100);
  syncOpacity(opacityPct);

  if (sessSel) {
    const list = music.sessions || [];
    if (list.length > 1) {
      sessSel.style.display = 'block';
      const sig = `${list.map((s) => s.id).join('|')}::${music.sessionId}`;
      if (sessSel.dataset.sig !== sig) {
        sessSel.dataset.sig = sig;
        sessSel.replaceChildren(
          ...list.map((s) => {
            const opt = document.createElement('option');
            opt.value = s.id;
            opt.textContent = s.label;
            opt.selected = s.id === music.sessionId;
            return opt;
          }),
        );
      }
    } else {
      sessSel.style.display = 'none';
    }
  }

  // Unified symmetric center-mirrored waveform
  const peak = music.audioPeak || 0;
  const now = performance.now();
  const active = music.isPlaying && peak > 0.001;
  const half = Math.floor(waveBars.length / 2);
  for (let i = 0; i < half; i++) {
    const weight = 0.28 + ((i + 1) / Math.max(1, half)) * 0.72;
    const wave = 0.3 + 0.7 * Math.abs(Math.sin(now / 95 + i * 0.55) * Math.cos(now / 160 - i * 0.25));
    const h = active ? Math.min(38, 5 + peak * 112 * weight * wave) : 5;
    const op = active ? '0.95' : '0.35';
    const leftBar = waveBars[i];
    const rightBar = waveBars[waveBars.length - 1 - i];
    if (leftBar) {
      leftBar.style.height = `${h.toFixed(1)}px`;
      leftBar.style.opacity = op;
    }
    if (rightBar) {
      rightBar.style.height = `${h.toFixed(1)}px`;
      rightBar.style.opacity = op;
    }
  }

  renderLyrics();
}

async function patchEnhCfg(patch) {
  const prev = enhCfg;
  enhCfg = { ...enhCfg, ...patch };
  try {
    if (isTauri) {
      enhCfg = (await invokeCmd('patch_enhancements_config', { patch })) || enhCfg;
    }
  } catch {
    enhCfg = prev;
  }
  renderUI();
}

async function init() {
  waveBars = Array.from(document.querySelectorAll('#af-wave .af-wave-bar'));
  syncVolume = createDial(document.getElementById('vol-slider'));
  syncOpacity = createDial(document.getElementById('bar-opacity-slider'));
  document.getElementById('btn-close')?.addEventListener('click', () => void invokeCmd('hide_music_panel'));
  const coverEl = document.getElementById('af-cover');
  coverEl?.addEventListener('click', () => {
    void invokeCmd('media_control', { action: 'play_pause' });
  });
  coverEl?.addEventListener(
    'wheel',
    (e) => {
      e.preventDefault();
      e.stopPropagation();
      const now = Date.now();
      if (now - lastWheelAt < 260) return;
      lastWheelAt = now;
      void invokeCmd('media_control', { action: e.deltaY < 0 ? 'prev' : 'next' });
    },
    { passive: false },
  );
  document.getElementById('btn-mute')?.addEventListener('click', () => void invokeCmd('toggle_master_mute'));
  document.getElementById('vol-slider')?.addEventListener('input', (e) => {
    const v = Math.max(0, Math.min(1, Number(e.target.value) / 100));
    music.volume = v;
    if (v > 0) music.muted = false;
    volLockUntil = Date.now() + 300;
    void invokeCmd('set_master_volume', { volume: v });
  });
  const barOpacitySlider = document.getElementById('bar-opacity-slider');
  barOpacitySlider?.addEventListener('change', (e) => {
    void patchEnhCfg({ musicBarOpacity: Number(e.target.value) / 100 });
  });
  document.getElementById('af-shell')?.addEventListener(
    'wheel',
    (e) => {
      e.preventDefault();
      const delta = e.deltaY < 0 ? 0.05 : -0.05;
      const nextVol = Math.max(0, Math.min(1, (music.volume ?? 1) + delta));
      music.volume = nextVol;
      if (nextVol > 0) music.muted = false;
      volLockUntil = Date.now() + 300;
      syncVolume(Math.round(nextVol * 100), Boolean(music.muted));
      void invokeCmd('set_master_volume', { volume: nextVol });
    },
    { passive: false },
  );
  document.getElementById('sess-select')?.addEventListener('change', (e) => {
    void invokeCmd('select_media_session', { sessionId: e.target.value });
  });
  const seekBar = document.getElementById('seek-bar');
  const calcSeekMs = (clientX) => {
    const r = seekBar.getBoundingClientRect();
    const ratio = Math.max(0, Math.min(1, (clientX - r.left) / Math.max(1, r.width)));
    return Math.round(ratio * music.durationMs);
  };
  const applySeekPreview = (ms) => {
    seekPreviewMs = ms;
    const pct = music.durationMs > 0 ? Math.min(100, (ms / music.durationMs) * 100) : 0;
    const seekFill = document.getElementById('seek-fill');
    const seekThumb = document.getElementById('seek-thumb');
    const tPos = document.getElementById('t-pos');
    if (seekFill) seekFill.style.width = `${pct.toFixed(1)}%`;
    if (seekThumb) seekThumb.style.left = `${pct.toFixed(1)}%`;
    if (tPos) tPos.textContent = fmtMs(ms);
    renderLyrics();
  };
  seekBar?.addEventListener('pointerdown', (e) => {
    if (!music.durationMs) return;
    isSeeking = true;
    seekBar.setPointerCapture?.(e.pointerId);
    applySeekPreview(calcSeekMs(e.clientX));
  });
  seekBar?.addEventListener('pointermove', (e) => {
    if (!isSeeking || !music.durationMs) return;
    applySeekPreview(calcSeekMs(e.clientX));
  });
  const finishSeek = (e) => {
    if (!isSeeking) return;
    isSeeking = false;
    const targetMs = calcSeekMs(e.clientX);
    if (music.canSeek === false) {
      seekNoticeText = `${music.source || '当前播放器'} 未开放系统进度跳转`;
      clearTimeout(seekNoticeTimer);
      seekNoticeTimer = setTimeout(() => {
        seekNoticeText = '';
        renderUI();
      }, 2200);
      renderUI();
      return;
    }
    posAnchorMs = targetMs;
    posAnchorAt = performance.now();
    music.positionMs = targetMs;
    void invokeCmd('media_seek', { positionMs: targetMs });
    renderUI();
  };
  seekBar?.addEventListener('pointerup', finishSeek);
  seekBar?.addEventListener('pointercancel', () => {
    isSeeking = false;
    renderUI();
  });

  if (isTauri) {
    await listenEvt('pet-enhancements', (nextCfg) => {
      if (nextCfg) {
        enhCfg = { ...enhCfg, ...nextCfg };
        renderUI();
      }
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
      if (keyChanged && next.title) {
        void loadLyrics(next.title, next.artist);
      }
      renderUI();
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
        renderUI();
      }
    });

    await listenEvt('pet-lyrics', (payload) => {
      if (!payload || !payload.key) return;
      const parsed = parseLrc(payload.lrc || '');
      putBounded(lrcCache, payload.key, { lines: parsed, source: payload.source || '' }, 12);
      if (payload.key === currentTrackKey) {
        currentLrc = parsed;
        lrcSourceLabel = payload.source || '';
        renderUI();
      }
    });

    const loadedCfg = await invokeCmd('get_enhancements_config');
    if (loadedCfg) enhCfg = { ...enhCfg, ...loadedCfg };
    const initMusic = await invokeCmd('get_music_state');
    if (initMusic) {
      updatePosAnchor(initMusic, true);
      music = initMusic;
      if (initMusic.title && initMusic.coverDataUrl) {
        putBounded(coverByKey, `${initMusic.title}::${initMusic.artist || ''}`, initMusic.coverDataUrl, 4);
      }
    }
    if (music.title) void loadLyrics(music.title, music.artist);
    renderUI();

    window.addEventListener('focus', async () => {
      if (music.running && !music.coverDataUrl) {
        const fresh = await invokeCmd('get_music_state');
        if (fresh?.coverDataUrl) {
          music.coverDataUrl = fresh.coverDataUrl;
          renderUI();
        }
      }
    });
  } else {
    renderUI();
  }

  setInterval(() => {
    if (music.running && music.isPlaying && !isSeeking) {
      const livePos = getLivePositionMs();
      const pct = music.durationMs > 0 ? Math.min(100, (livePos / music.durationMs) * 100) : 0;
      const seekFill = document.getElementById('seek-fill');
      const seekThumb = document.getElementById('seek-thumb');
      const tPos = document.getElementById('t-pos');
      if (seekFill) seekFill.style.width = `${pct.toFixed(1)}%`;
      if (seekThumb) seekThumb.style.left = `${pct.toFixed(1)}%`;
      if (tPos) tPos.textContent = fmtMs(livePos);
    }
    if (!isSeeking) renderLyrics();
  }, 100);
}

void init();

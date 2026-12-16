export const isTauri = typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;

export const DEFAULT_CFG = {
  glasses: false,
  headphones: false,
  hat: 'none',
  bowtie: false,
  coffee: false,
  theme: 'default',
  wpmEffectsEnabled: true,
  rageThresholdWpm: 70,
  musicBounceEnabled: true,
  musicNodScale: 1.0,
  showMusicNotes: true,
  showLyrics: true,
  showTopMusicBar: true,
  musicBarOpacity: 0.58,
  pomodoroWorkMin: 25,
  pomodoroBreakMin: 5,
  waterReminderMin: 45,
  proactiveBubbleEnabled: true,
  proactiveBubbleIntervalMin: 10,
  aiApiBase: 'https://api.openai.com/v1',
  aiApiKey: '',
  aiModel: 'gpt-4o-mini',
  aiSystemPrompt: '你是一只陪伴用户办公的桌面小猫，说话简洁温暖、有帮助，偶尔带一点可爱的猫猫语气。',
  panelKeepAlive: false,
  dynamicIslandEnabled: false,
  dynamicIslandPosition: 'center',
  customBreedPresets: [],
};

export async function invokeCmd(cmd, args = {}) {
  if (!isTauri) return null;
  return window.__TAURI_INTERNALS__.invoke(cmd, args);
}

export async function emitEvt(event, payload) {
  if (!isTauri) return;
  await invokeCmd('plugin:event|emit_to', {
    target: { kind: 'AnyLabel', label: 'main' },
    event,
    payload,
  });
}

export async function listenEvt(event, cb) {
  if (!isTauri) return () => {};
  const rid = await invokeCmd('plugin:event|listen', {
    event,
    target: { kind: 'Any' },
    handler: window.__TAURI_INTERNALS__.transformCallback((e) => cb(e.payload)),
  });
  return () => void invokeCmd('plugin:event|unlisten', { event, eventId: rid });
}

export function putBounded(map, key, val, maxSize) {
  if (map.has(key)) map.delete(key);
  while (map.size >= maxSize) {
    const first = map.keys().next().value;
    if (first === undefined) break;
    map.delete(first);
  }
  map.set(key, val);
}

export function parseLrc(text) {
  if (!text) return [];
  const clean = text.replace(/^\uFEFF/, '');
  let offsetMs = 0;
  const offMatch = /\[offset:([+-]?\d+)\]/i.exec(clean);
  if (offMatch) offsetMs = Number(offMatch[1]) || 0;

  const out = [];
  const tagRe = /\[(\d{1,2}):(\d{2})(?:\.(\d{1,3}))?\]/g;
  for (const raw of clean.split(/\r?\n/)) {
    tagRe.lastIndex = 0;
    const times = [];
    let m;
    let lastIdx = 0;
    while ((m = tagRe.exec(raw)) !== null) {
      const t =
        Number(m[1]) * 60 +
        Number(m[2]) +
        Number((m[3] || '0').padEnd(3, '0').slice(0, 3)) / 1000 -
        offsetMs / 1000;
      times.push(Math.max(0, t));
      lastIdx = tagRe.lastIndex;
    }
    if (times.length === 0) continue;
    const line = raw.slice(lastIdx).trim();
    if (!line) continue;
    for (const t of times) {
      out.push({ time: t, text: line });
    }
  }
  return out.sort((a, b) => a.time - b.time);
}

export function escapeHtml(str) {
  return String(str ?? '')
    .replaceAll('&', '&amp;')
    .replaceAll('<', '&lt;')
    .replaceAll('>', '&gt;')
    .replaceAll('"', '&quot;')
    .replaceAll("'", '&#39;');
}

export function isLocalAiBase(url) {
  try {
    const host = new URL(String(url || '').trim()).hostname.toLowerCase();
    return host === 'localhost' || host === '127.0.0.1' || host === '::1' || host === '[::1]';
  } catch {
    return false;
  }
}

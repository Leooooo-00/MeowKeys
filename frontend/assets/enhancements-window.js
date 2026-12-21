import {
  isTauri,
  invokeCmd,
  listenEvt,
  emitEvt,
  escapeHtml,
  DEFAULT_CFG,
} from './shared.js';

const BREED_LABELS = {
  black: '黑猫',
  siamese: '暹罗猫',
  huangzongzi: '黄粽子',
  wangcai: '旺财',
  tuxedo: '奶牛猫',
  ragdoll: '布偶猫',
  bengal: '豹猫',
  lihua: '狸花猫',
};

const NOD_MODES = [
  { enabled: false, scale: 1.0, label: '关' },
  { enabled: true, scale: 0.5, label: '微弱' },
  { enabled: true, scale: 1.0, label: '柔和' },
  { enabled: true, scale: 1.5, label: '适中' },
  { enabled: true, scale: 2.0, label: '活泼' },
  { enabled: true, scale: 2.5, label: '摇滚' },
];

function getNodModeIndex(c) {
  if (c.musicBounceEnabled === false) return 0;
  const s = Number(c.musicNodScale ?? 1.0) || 1.0;
  let bestIdx = 2;
  let bestDist = Infinity;
  for (let i = 1; i < NOD_MODES.length; i++) {
    const d = Math.abs(NOD_MODES[i].scale - s);
    if (d < bestDist) {
      bestDist = d;
      bestIdx = i;
    }
  }
  return bestIdx;
}

const DEFAULT_SETTINGS = {
  language: 'auto',
  keyboardSound: false,
  mouseSound: false,
  keyboardTone: 'mx-blue',
  mouseTone: 'crisp',
  keyboardVolume: 100,
  mouseVolume: 100,
  keyboardLayout: 'auto',
  breed: 'black',
  breedNames: {},
  handoverAnimation: true,
  duelVoice: true,
  autoSwap: false,
  autoSwapMinutes: 30,
  scale: 1,
  mirrorMode: false,
  showKeyLabels: true,
  showKeyBubbles: true,
  privacyMode: false,
  paused: false,
  clickThrough: false,
  streamBackground: 'transparent',
  alwaysOnTop: true,
  showOnAllSpaces: true,
  reducedMotion: false,
  hideInFullscreen: true,
  fullscreenTargets: [],
};

let settings = { ...DEFAULT_SETTINGS };
let petHidden = false;
let autostart = false;
let cfg = { ...DEFAULT_CFG };
let stats = { date: '', todayKeys: 0, todayClicks: 0, peakWpm: 0, currentWpm: 0, breedSeconds: {} };
let activeTab = 'settings';
const odometerValues = new Map();
let suppressRerenderUntil = 0;
let settingsSeq = 0;
let cfgSeq = 0;

// ── 自动更新（Gitee / GitHub Releases）──
let appVersion = '';
let upd = { kind: 'idle', info: null, percent: null, downloaded: 0, path: '', error: '' };
const UPDATE_PAGES = {
  gitee: 'https://gitee.com/chenyu_li/meowkeys/releases',
  github: 'https://github.com/Leooooo-00/MeowKeys/releases/latest',
};

function fmtBytes(n) {
  const v = Number(n) || 0;
  if (v >= 1024 * 1024) return `${(v / 1024 / 1024).toFixed(1)} MB`;
  if (v >= 1024) return `${Math.round(v / 1024)} KB`;
  return `${v} B`;
}

function progressText() {
  if (upd.percent == null) return fmtBytes(upd.downloaded);
  return `${Math.floor(upd.percent)}%`;
}

function renderUpdateCard() {
  const card = document.getElementById('upd-card');
  if (!card) return;
  const info = upd.info;
  const ver = escapeHtml(info?.version || '');
  const pageBtns = `
    <button class="btn" data-upd="gitee">Gitee 下载页</button>
    <button class="btn" data-upd="github">GitHub 下载页</button>`;
  let status = '启动后会自动检查一次新版本';
  let actions = '<button class="btn primary" data-upd="check">检查更新</button>';
  let extra = '';
  switch (upd.kind) {
    case 'checking':
      status = '正在检查更新…';
      actions = '<button class="btn" disabled>检查中…</button>';
      break;
    case 'latest':
      status = `已是最新版本 ✓${info?.version ? `（线上 v${ver}）` : ''}`;
      break;
    case 'available':
      status = `🎉 发现新版本 v${ver}${info?.size ? ` · ${fmtBytes(info.size)}` : ''}`;
      actions = `${info?.file ? '<button class="btn primary" data-upd="download">立即更新</button>' : ''}${pageBtns}`;
      if (info?.notes) extra = `<div class="upd-notes">${escapeHtml(info.notes)}</div>`;
      break;
    case 'downloading':
      status = `正在下载 v${ver}… <span id="upd-pct">${progressText()}</span>`;
      extra = `<div class="upd-progress"><i id="upd-bar" style="width:${upd.percent ?? 0}%"></i></div>`;
      actions = '<button class="btn" data-upd="cancel">取消</button>';
      break;
    case 'downloaded':
      status = `v${ver} 已下载完成，安装时会自动关闭并重启 MeowKeys`;
      actions = '<button class="btn" data-upd="reveal">打开所在文件夹</button><button class="btn primary" data-upd="install">安装并重启</button>';
      break;
    case 'installing':
      status = '正在启动安装程序，MeowKeys 即将退出…';
      actions = '';
      break;
    case 'error':
      status = `<span class="upd-err">${escapeHtml(upd.error)}</span>`;
      actions = `<button class="btn primary" data-upd="check">重试</button>${pageBtns}`;
      break;
    default:
      break;
  }
  card.innerHTML = `
    <div class="row"><span>当前版本</span><span class="muted">v${escapeHtml(appVersion || '-')}</span></div>
    <div class="row"><span class="upd-status">${status}</span></div>
    ${extra}
    ${actions ? `<div class="row upd-actions">${actions}</div>` : ''}`;
  card.querySelectorAll('[data-upd]').forEach((btn) => {
    btn.addEventListener('click', () => void onUpdateAction(btn.dataset.upd));
  });
}

async function onUpdateAction(action) {
  if (!isTauri) return;
  const info = upd.info;
  if (action === 'gitee' || action === 'github') {
    const url = (action === 'gitee' ? info?.giteePage : info?.githubPage) || UPDATE_PAGES[action];
    try { await invokeCmd('open_link', { url }); } catch (e) { showToast(String(e), 'error'); }
    return;
  }
  if (action === 'check') {
    upd = { ...upd, kind: 'checking', error: '' };
    renderUpdateCard();
    try {
      const next = await invokeCmd('check_update');
      upd = { kind: next?.available ? 'available' : 'latest', info: next, percent: null, downloaded: 0, path: '', error: '' };
      if (!next?.available) showToast('已是最新版本');
    } catch (e) {
      upd = { ...upd, kind: 'error', error: String(e || '检查更新失败') };
    }
    renderUpdateCard();
    return;
  }
  if (action === 'download' && info?.file) {
    upd = { ...upd, kind: 'downloading', percent: 0, downloaded: 0, error: '' };
    renderUpdateCard();
    try {
      const res = await invokeCmd('download_update', { file: info.file, mirrors: info.mirrors || [], version: info.version });
      upd = { ...upd, kind: 'downloaded', path: res?.path || '' };
    } catch (e) {
      const msg = String(e || '');
      upd = msg.includes('已取消')
        ? { ...upd, kind: 'available' }
        : { ...upd, kind: 'error', error: `${msg}。可以点击下方按钮前往网页手动下载。` };
    }
    renderUpdateCard();
    return;
  }
  if (action === 'cancel') {
    await invokeCmd('cancel_update');
    return;
  }
  if (action === 'reveal') {
    try { await invokeCmd('reveal_download', { path: upd.path }); } catch (e) { showToast(String(e), 'error'); }
    return;
  }
  if (action === 'install') {
    upd = { ...upd, kind: 'installing' };
    renderUpdateCard();
    try {
      await invokeCmd('install_update', { path: upd.path });
    } catch (e) {
      upd = { ...upd, kind: 'error', error: String(e || '启动安装程序失败') };
      renderUpdateCard();
    }
  }
}

async function patchSettings(patch, { rerender = true } = {}) {
  const previous = settings;
  const seq = ++settingsSeq;
  settings = { ...settings, ...patch };
  if (!rerender) suppressRerenderUntil = Date.now() + 850;
  try {
    if (isTauri) {
      const updated = await invokeCmd('update_settings', { patch });
      if (seq === settingsSeq && updated) settings = { ...DEFAULT_SETTINGS, ...updated };
    }
    if (rerender) renderBody();
  } catch (error) {
    if (seq === settingsSeq) settings = previous;
    showSaveError(error);
    renderBody();
  }
}

async function saveCfg(patch, { rerender = true } = {}) {
  const previous = cfg;
  const seq = ++cfgSeq;
  cfg = { ...cfg, ...patch };
  if (!rerender) suppressRerenderUntil = Date.now() + 850;
  try {
    if (isTauri) {
      const updated = await invokeCmd('patch_enhancements_config', { patch });
      if (seq === cfgSeq && updated) cfg = updated;
    }
    if (rerender) renderBody();
  } catch (error) {
    if (seq === cfgSeq) cfg = previous;
    showSaveError(error);
    renderBody();
  }
}

function showSaveError(error) {
  console.error('Settings save failed', error);
  showToast(`保存失败，请检查磁盘空间或文件权限。${String(error || '').slice(0, 120)}`, 'error');
}

function showToast(message, type = 'success') {
  let stack = document.querySelector('.mk-toast-stack');
  if (!stack) {
    stack = document.createElement('div');
    stack.className = 'mk-toast-stack';
    stack.setAttribute('aria-live', 'polite');
    stack.setAttribute('aria-relevant', 'additions');
    document.body.appendChild(stack);
  }
  const toast = document.createElement('div');
  toast.className = `mk-toast ${type}`;
  toast.setAttribute('role', type === 'error' ? 'alert' : 'status');
  toast.textContent = message;
  stack.appendChild(toast);
  while (stack.children.length > 4) stack.firstElementChild.remove();
  setTimeout(() => toast.remove(), 4200);
}

function syncRangeFill(el, snapTilt = false) {
  if (!el) return;
  const min = Number(el.min || 0);
  const max = Number(el.max || 100);
  const val = Number(el.value || 0);
  const pct = max > min ? Math.max(0, Math.min(100, ((val - min) / (max - min)) * 100)) : 0;
  el.style.setProperty('--range-pct', `${pct}%`);
  if (snapTilt) window.__mkTiltSync?.(el);
}

function updateTabSlider(nav = document.querySelector('.tabs')) {
  const selected = nav?.querySelector('.tab.active');
  if (!selected) return;
  nav.style.setProperty('--tab-slider-left', `${selected.offsetLeft}px`);
  nav.style.setProperty('--tab-slider-top', `${selected.offsetTop + selected.offsetHeight - 4}px`);
  nav.style.setProperty('--tab-slider-width', `${selected.offsetWidth}px`);
}

function odometer(value, key) {
  const text = String(value ?? 0);
  const changed = odometerValues.get(key) !== text;
  odometerValues.set(key, text);
  return `<span class="mk-odometer" aria-label="${text}">${[...text].map((digit, index) => `<span class="mk-odometer-digit" style="animation-delay:${changed ? index * 24 : 0}ms;animation-name:${changed ? 'mk-odo-in' : 'none'}">${digit}</span>`).join('')}</span>`;
}

function renderShell() {
  const root = document.getElementById('app');
  if (!root) return;
  root.innerHTML = `
    <div class="shell">
      <div class="shell-inner">
        <header class="head" data-tauri-drag-region>
          <h1 data-tauri-drag-region>MeowKeys · 控制面板</h1>
          <button class="af-close" id="panel-hide" title="隐藏面板">
            <svg width="12" height="12" viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round"><path d="M2 2l8 8M10 2l-8 8"/></svg>
          </button>
        </header>
        <nav class="tabs">
          <button class="tab ${activeTab === 'settings' ? 'active' : ''}" aria-selected="${activeTab === 'settings'}" role="tab" data-t="settings">设置</button>
          <button class="tab ${activeTab === 'stats' ? 'active' : ''}" aria-selected="${activeTab === 'stats'}" role="tab" data-t="stats">打工统计</button>
          <button class="tab ${activeTab === 'pomo' ? 'active' : ''}" aria-selected="${activeTab === 'pomo'}" role="tab" data-t="pomo">番茄/喝水</button>
          <button class="tab ${activeTab === 'look' ? 'active' : ''}" aria-selected="${activeTab === 'look'}" role="tab" data-t="look">主题/互动</button>
          <button class="tab ${activeTab === 'custom' ? 'active' : ''}" aria-selected="${activeTab === 'custom'}" role="tab" data-t="custom">自定义</button>
          <button class="tab ${activeTab === 'wheel' ? 'active' : ''}" aria-selected="${activeTab === 'wheel'}" role="tab" data-t="wheel">窗口切换</button>
        </nav>
        <section class="body" id="win-body"></section>
      </div>
    </div>
  `;
  root.querySelector('#panel-hide')?.addEventListener('click', () => void invokeCmd('hide_enhancements_panel'));
  root.querySelectorAll('[data-t]').forEach((btn) => {
    btn.addEventListener('click', () => {
      activeTab = btn.dataset.t;
      root.querySelectorAll('[data-t]').forEach((b) => { b.classList.toggle('active', b === btn); b.setAttribute('aria-selected', String(b === btn)); });
      updateTabSlider(root.querySelector('.tabs'));
      renderBody();
    });
  });
  updateTabSlider(root.querySelector('.tabs'));
  renderBody();
}

window.addEventListener('resize', () => updateTabSlider());

function renderSettingsTab(body) {
  const breeds = Object.keys(BREED_LABELS);
  body.innerHTML = `
    <div class="section-sub">猫咪品种（点击换猫，可自定义昵称）</div>
    <div class="breed-grid">
      ${breeds
        .map(
          (b) => `
        <div class="breed-item ${settings.breed === b ? 'active' : ''}" data-breed="${b}">
          <div><strong>${escapeHtml(settings.breedNames?.[b] || BREED_LABELS[b])}</strong></div>
          <input type="text" data-rename="${b}" placeholder="原名：${BREED_LABELS[b]}" value="${escapeHtml(settings.breedNames?.[b] ?? '')}">
        </div>`,
        )
        .join('')}
    </div>

    <div class="section-sub">外观与动效</div>
    <div class="card">
      <div class="row"><span>切换猫咪对峙动画</span><input type="checkbox" id="s-handover" ${settings.handoverAnimation ? 'checked' : ''}></div>
      <div class="row"><span>对峙配音</span><input type="checkbox" id="s-duel" ${settings.duelVoice ? 'checked' : ''}></div>
      <div class="row"><span>定时自动轮班换猫</span><input type="checkbox" id="s-autoswap" ${settings.autoSwap ? 'checked' : ''}></div>
      <div class="row"><span>轮班间隔（分钟）</span><input type="number" id="s-swapmin" min="1" max="240" step="1" value="${settings.autoSwapMinutes}"></div>
      <div class="row"><span>桌宠缩放 (${Number(settings.scale).toFixed(2)}x)</span><input type="range" id="s-scale" min="0.5" max="2" step="0.05" value="${settings.scale}"></div>
      <div class="row"><span>水平镜像翻转</span><input type="checkbox" id="s-mirror" ${settings.mirrorMode ? 'checked' : ''}></div>
      <div class="row"><span>窗口始终置顶</span><input type="checkbox" id="s-top" ${settings.alwaysOnTop ? 'checked' : ''}></div>
      <div class="row"><span>完全鼠标穿透</span><input type="checkbox" id="s-click" ${settings.clickThrough ? 'checked' : ''}></div>
      <div class="row"><span>减少动态效果</span><input type="checkbox" id="s-reduced" ${settings.reducedMotion ? 'checked' : ''}></div>
      <div class="row"><span>屏幕顶部灵动岛</span><input type="checkbox" id="s-island" ${cfg.dynamicIslandEnabled ? 'checked' : ''}></div>
      <div class="row">
        <span>灵动岛位置</span>
        <select id="s-island-pos">
          <option value="center" ${cfg.dynamicIslandPosition === 'center' || !cfg.dynamicIslandPosition ? 'selected' : ''}>居中</option>
          <option value="left" ${cfg.dynamicIslandPosition === 'left' ? 'selected' : ''}>左侧</option>
          <option value="right" ${cfg.dynamicIslandPosition === 'right' ? 'selected' : ''}>右侧</option>
        </select>
      </div>
    </div>

    <div class="section-sub">键鼠与音效</div>
    <div class="card">
      <div class="row"><span>暂停键鼠同步</span><input type="checkbox" id="s-paused" ${settings.paused ? 'checked' : ''}></div>
      <div class="row"><span>显示键帽刻字</span><input type="checkbox" id="s-labels" ${settings.showKeyLabels ? 'checked' : ''}></div>
      <div class="row"><span>显示按键气泡</span><input type="checkbox" id="s-bubbles" ${settings.showKeyBubbles ? 'checked' : ''}></div>
      <div class="row"><span>键盘敲击音效</span><input type="checkbox" id="s-ksound" ${settings.keyboardSound ? 'checked' : ''}></div>
      <div class="row">
        <span>键盘轴体音色</span>
        <select id="s-ktone">
          <option value="mx-blue" ${settings.keyboardTone === 'mx-blue' ? 'selected' : ''}>MX Blue · 青轴</option>
          <option value="mx-clear" ${settings.keyboardTone === 'mx-clear' ? 'selected' : ''}>MX Clear · 段落轴</option>
          <option value="mahjong" ${settings.keyboardTone === 'mahjong' ? 'selected' : ''}>Rainy75 · 麻将音</option>
        </select>
      </div>
      <div class="row"><span>键盘音量 (${settings.keyboardVolume}%)</span><input type="range" id="s-kvol" min="0" max="100" value="${settings.keyboardVolume}"></div>
      <div class="row"><span>鼠标点击音效</span><input type="checkbox" id="s-msound" ${settings.mouseSound ? 'checked' : ''}></div>
      <div class="row">
        <span>鼠标微动音色</span>
        <select id="s-mtone">
          <option value="crisp" ${settings.mouseTone === 'crisp' ? 'selected' : ''}>清脆点击</option>
          <option value="g502" ${settings.mouseTone === 'g502' ? 'selected' : ''}>罗技 G502</option>
        </select>
      </div>
      <div class="row"><span>鼠标音量 (${settings.mouseVolume}%)</span><input type="range" id="s-mvol" min="0" max="100" value="${settings.mouseVolume}"></div>
    </div>

    <div class="section-sub">音乐</div>
    <div class="card">
      <div class="row"><span>猫头上方音乐框</span><input type="checkbox" id="m-topbar" ${cfg.showTopMusicBar !== false ? 'checked' : ''}></div>
      <div class="row"><span>桌面浮动歌词</span><input type="checkbox" id="m-lyrics" ${cfg.showLyrics !== false ? 'checked' : ''}></div>
      <div class="row"><span>小猫头上冒出音符</span><input type="checkbox" id="m-notes" ${cfg.showMusicNotes !== false ? 'checked' : ''}></div>
      <div class="row">
        <span>小猫音乐点头幅度</span>
        <select id="m-nod">
          ${NOD_MODES.map((m, idx) => `<option value="${idx}" ${getNodModeIndex(cfg) === idx ? 'selected' : ''}>${m.label}</option>`).join('')}
        </select>
      </div>
    </div>

    <div class="section-sub">隐私与系统</div>
    <div class="card">
      <div class="row"><span>手动隐私模式（隐藏具体键位）</span><input type="checkbox" id="s-priv" ${settings.privacyMode ? 'checked' : ''}></div>
      <div class="row"><span>全屏应用时自动收起</span><input type="checkbox" id="s-fs" ${settings.hideInFullscreen ? 'checked' : ''}></div>
      <div class="row"><span>面板常驻隐藏模式（秒开，略增内存）</span><input type="checkbox" id="s-keepalive" ${cfg.panelKeepAlive ? 'checked' : ''}></div>
      <div class="row"><span>开机自启动</span><input type="checkbox" id="s-auto" ${autostart ? 'checked' : ''}></div>
      <div class="row">
        <button class="btn" id="s-reset-pos">重置桌宠位置</button>
        <button class="btn" id="s-toggle-pet">${petHidden ? '显示桌宠' : '隐藏桌宠'}</button>
        <button class="btn primary" id="s-quit">退出应用</button>
      </div>
    </div>

    <div class="section-sub">关于与更新</div>
    <div class="card" id="upd-card"></div>
  `;
  renderUpdateCard();

  body.querySelectorAll('[data-breed]').forEach((item) => {
    item.addEventListener('click', (e) => {
      if (e.target.tagName === 'INPUT') return;
      void patchSettings({ breed: item.dataset.breed });
    });
  });

  body.querySelectorAll('[data-rename]').forEach((inp) => {
    inp.addEventListener('change', () => {
      const b = inp.dataset.rename;
      const val = inp.value.trim().slice(0, 24);
      const nextNames = { ...(settings.breedNames || {}) };
      if (val) nextNames[b] = val;
      else delete nextNames[b];
      void patchSettings({ breedNames: nextNames });
    });
  });

  const bindBool = (sel, key) => {
    body.querySelector(sel)?.addEventListener('change', (e) => void patchSettings({ [key]: e.target.checked }));
  };
  bindBool('#s-handover', 'handoverAnimation');
  bindBool('#s-duel', 'duelVoice');
  bindBool('#s-autoswap', 'autoSwap');
  bindBool('#s-mirror', 'mirrorMode');
  bindBool('#s-top', 'alwaysOnTop');
  bindBool('#s-click', 'clickThrough');
  bindBool('#s-reduced', 'reducedMotion');
  body.querySelector('#s-island')?.addEventListener('change', (e) => {
    void saveCfg({ dynamicIslandEnabled: e.target.checked }, { rerender: false });
  });
  body.querySelector('#s-island-pos')?.addEventListener('change', (e) => {
    void saveCfg({ dynamicIslandPosition: e.target.value }, { rerender: false });
  });
  bindBool('#s-paused', 'paused');
  bindBool('#s-labels', 'showKeyLabels');
  bindBool('#s-bubbles', 'showKeyBubbles');
  bindBool('#s-ksound', 'keyboardSound');
  bindBool('#s-msound', 'mouseSound');
  bindBool('#s-priv', 'privacyMode');
  bindBool('#s-fs', 'hideInFullscreen');

  body.querySelector('#s-swapmin')?.addEventListener('change', (e) => {
    void patchSettings({ autoSwapMinutes: Math.max(1, Math.min(240, Number(e.target.value) || 30)) }, { rerender: false });
  });
  const scaleInput = body.querySelector('#s-scale');
  syncRangeFill(scaleInput, true);
  scaleInput?.addEventListener('input', (e) => {
    syncRangeFill(e.target);
    const label = e.target.closest('.row')?.firstElementChild;
    if (label) label.textContent = `桌宠缩放 (${Number(e.target.value).toFixed(2)}x)`;
  });
  scaleInput?.addEventListener('change', (e) => {
    void patchSettings({ scale: Number(e.target.value) || 1 });
  });
  const kvolInput = body.querySelector('#s-kvol');
  syncRangeFill(kvolInput, true);
  kvolInput?.addEventListener('input', (e) => {
    syncRangeFill(e.target);
    const label = e.target.closest('.row')?.firstElementChild;
    if (label) label.textContent = `键盘音量 (${e.target.value}%)`;
  });
  kvolInput?.addEventListener('change', (e) => {
    void patchSettings({ keyboardVolume: Number(e.target.value) });
  });
  const mvolInput = body.querySelector('#s-mvol');
  syncRangeFill(mvolInput, true);
  mvolInput?.addEventListener('input', (e) => {
    syncRangeFill(e.target);
    const label = e.target.closest('.row')?.firstElementChild;
    if (label) label.textContent = `鼠标音量 (${e.target.value}%)`;
  });
  mvolInput?.addEventListener('change', (e) => {
    void patchSettings({ mouseVolume: Number(e.target.value) });
  });
  body.querySelector('#s-ktone')?.addEventListener('change', (e) => void patchSettings({ keyboardTone: e.target.value }));
  body.querySelector('#s-mtone')?.addEventListener('change', (e) => void patchSettings({ mouseTone: e.target.value }));

  body.querySelector('#m-topbar')?.addEventListener('change', (e) => {
    void saveCfg({ showTopMusicBar: e.target.checked }, { rerender: false });
  });
  body.querySelector('#m-lyrics')?.addEventListener('change', (e) => {
    void saveCfg({ showLyrics: e.target.checked }, { rerender: false });
  });
  body.querySelector('#m-notes')?.addEventListener('change', (e) => {
    void saveCfg({ showMusicNotes: e.target.checked }, { rerender: false });
  });
  body.querySelector('#m-nod')?.addEventListener('change', (e) => {
    const mode = NOD_MODES[Number(e.target.value)] || NOD_MODES[2];
    void saveCfg({ musicBounceEnabled: mode.enabled, musicNodScale: mode.scale }, { rerender: false });
  });

  body.querySelector('#s-keepalive')?.addEventListener('change', (e) => {
    void saveCfg({ panelKeepAlive: e.target.checked }, { rerender: false });
  });
  body.querySelector('#s-auto')?.addEventListener('change', async (e) => {
    if (!isTauri) return;
    const prev = autostart;
    try {
      autostart = Boolean(await invokeCmd('set_autostart', { enabled: e.target.checked }));
      renderBody();
    } catch (error) {
      autostart = prev;
      e.target.checked = prev;
      showSaveError(error);
    }
  });
  body.querySelector('#s-reset-pos')?.addEventListener('click', () => void invokeCmd('reset_position'));
  body.querySelector('#s-toggle-pet')?.addEventListener('click', async () => {
    petHidden = !petHidden;
    await invokeCmd('set_pet_hidden', { hidden: petHidden });
    renderBody();
  });
  body.querySelector('#s-quit')?.addEventListener('click', () => void invokeCmd('quit_app'));
}

async function renderWheelTab(body) {
  body.innerHTML = '<div class="card" id="wheel-options">正在读取轮盘设置…</div>';
  const panel = body.firstElementChild;
  const defaults = { mouse: true, buttons: 3, mods: 3, key: 87, limit: 8 };
  let config, registered;
  try {
    [config, registered] = isTauri ? await invokeCmd('wheel_config') : [defaults, true];
  } catch (err) {
    panel.textContent = String(err);
    return;
  }
  if (!panel.isConnected) return;
  const keys = [...'ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789'].map(c => [c.charCodeAt(0), c]);
  for (let n = 1; n <= 11; n++) keys.push([111 + n, 'F' + n]);
  const modifiers = [[3, 'Ctrl + Alt'], [6, 'Ctrl + Shift'], [5, 'Alt + Shift'],
    [7, 'Ctrl + Alt + Shift'], [2, 'Ctrl'], [1, 'Alt'], [4, 'Shift']];
  const options = list => list.map(([value, text]) => `<option value="${value}">${text}</option>`).join('');
  panel.innerHTML = `
    <label class="row">触发方式
      <select id="wheel-trigger">
        <option value="mouse">鼠标右键 + 左键（先按右键）</option>
        <option value="middle">鼠标中键</option>
        <option value="back">鼠标侧键 1（后退）</option>
        <option value="forward">鼠标侧键 2（前进）</option>
        <option value="keyboard">键盘快捷键</option>
      </select>
    </label>
    <div class="row" id="wheel-keys">
      <strong>全局快捷键</strong>
      <div>
        <select aria-label="修饰键" id="wheel-mods">${options(modifiers)}</select>
        + <select aria-label="主键" id="wheel-key">${options(keys)}</select>
      </div>
    </div>
    <label class="row">最多显示的窗口数
      <span><input id="wheel-limit" type="range" min="2" max="12" step="1">
      <output for="wheel-limit"></output></span>
    </label>
    <div class="row">
      <button class="btn" id="wheel-reset">恢复默认值</button>
      <button class="btn primary" id="wheel-save">保存并应用</button>
    </div>
    <p role="status"></p>`;
  panel.insertAdjacentHTML('afterend', `
    <section class="card wheel-help">
      <strong>如何切换窗口</strong>
      <p id="wheel-instructions"></p>
      <p>移动鼠标高亮目标窗口，移回中心或按 Esc 取消。</p>
      <p>前台应用全屏时自动停用轮盘，退出全屏后恢复。</p>
      <p>当以管理员权限运行的程序（如任务管理器、安装程序）在前台时，轮盘鼠标快捷键会自动暂停失效（如需在管理员窗口使用，可以管理员身份运行 MeowKeys）。</p>
      <p>轮盘包含当前窗口和最小化窗口。切换前台时，已列出的窗口保持原位。同一浏览器窗口的标签页合并显示。</p>
    </section>`);
  const trigger = panel.querySelector('#wheel-trigger');
  const buttons = { mouse: 3, middle: 4, back: 8, forward: 16 };
  function updateMode() {
    const mouse = trigger.value !== 'keyboard';
    panel.querySelector('#wheel-keys').style.display = mouse ? 'none' : 'flex';
    const name = trigger.selectedOptions[0].textContent;
    body.querySelector('#wheel-instructions').textContent = trigger.value === 'mouse'
      ? '先按住鼠标右键，再按左键（间隔不超过 180 毫秒），移动鼠标选窗，松开任一键切换。左键单独使用完全不受影响。'
      : '按住' + name + '呼出轮盘，松开切换。' + (mouse ? '此键在非全屏时专用于轮盘。' : '');
    status.textContent = '';
  }
  trigger.onchange = updateMode;
  const mods = panel.querySelector('#wheel-mods');
  const key = panel.querySelector('#wheel-key');
  const limit = panel.querySelector('#wheel-limit');
  const status = panel.querySelector('[role=status]');
  const save = panel.querySelector('#wheel-save');
  function fill(values) {
    trigger.value = values.mouse ? (Object.keys(buttons).find(k => buttons[k] === values.buttons) || 'mouse') : 'keyboard';
    updateMode();
    mods.value = values.mods;
    key.value = values.key;
    window.__mkConcertinaSync?.(trigger);
    window.__mkConcertinaSync?.(mods);
    window.__mkConcertinaSync?.(key);
    limit.value = values.limit;
    syncRangeFill(limit, true);
    panel.querySelector('output').value = limit.value;
  }
  fill(config);
  if (!registered) status.textContent = config.mouse ? '鼠标监听或轮盘尚未就绪，请稍后重试。' : '键盘快捷键不可用，请更换组合或选择鼠标左右键。';
  limit.oninput = () => {
    syncRangeFill(limit);
    panel.querySelector('output').value = limit.value;
  };
  panel.querySelector('#wheel-reset').onclick = () => fill(defaults);
  save.onclick = async () => {
    save.disabled = true;
    const next = { mouse: trigger.value !== 'keyboard', buttons: buttons[trigger.value] || 3, mods: Number(mods.value), key: Number(key.value), limit: Number(limit.value) };
    try {
      await invokeCmd('save_wheel', { config: next });
      status.textContent = '';
      showToast('窗口切换设置已生效');
    } catch (err) {
      status.textContent = String(err);
    } finally {
      save.disabled = false;
    }
  };
}


let lastRenderedTab = activeTab;
function renderBody() {
  const body = document.getElementById('win-body');
  if (!body) return;
  const keepScroll = lastRenderedTab === activeTab ? body.scrollTop : 0;
  lastRenderedTab = activeTab;

  if (activeTab === 'wheel') {
    body.scrollTop = 0;
    return void renderWheelTab(body);
  }
  if (activeTab === 'settings') {
    renderSettingsTab(body);
    body.scrollTop = keepScroll;
    return;
  }

  if (activeTab === 'stats') {
    const topBreeds = Object.entries(stats.breedSeconds || {})
      .sort((a, b) => b[1] - a[1])
      .slice(0, 4)
      .map(([b, s]) => `${BREED_LABELS[b] || b} ${Math.round(s / 60)}m`)
      .join(' · ');

    body.innerHTML = `
      <div class="stat-grid">
        <div class="stat-box"><div class="stat-label">今日敲键</div><div class="stat-val">${odometer(stats.todayKeys, 'keys')}</div></div>
        <div class="stat-box"><div class="stat-label">今日点击</div><div class="stat-val">${odometer(stats.todayClicks, 'clicks')}</div></div>
        <div class="stat-box"><div class="stat-label">实时 WPM</div><div class="stat-val">${odometer(stats.currentWpm, 'wpm')}</div></div>
        <div class="stat-box"><div class="stat-label">峰值 WPM</div><div class="stat-val">${odometer(stats.peakWpm, 'peak')}</div></div>
      </div>
      <div class="card">
        <div class="row"><span>值班猫咪</span><span class="muted">${topBreeds || '刚刚开始'}</span></div>
        <div class="row"><span class="muted">Ctrl+Alt+C 显隐 · T 穿透 · N 换猫 · E 面板</span><button class="btn" id="r-stats">清零今日</button></div>
      </div>
    `;
    body.querySelector('#r-stats')?.addEventListener('click', async () => {
      if (isTauri) stats = await invokeCmd('reset_daily_stats');
      renderBody();
    });
  } else if (activeTab === 'pomo') {
    body.innerHTML = `
      <div class="card">
        <div class="row">
          <span>番茄钟控制（同步至主桌宠胶囊）</span>
          <div style="display:flex;gap:6px;">
            <button class="btn primary" id="p-toggle">开始 / 暂停</button>
            <button class="btn" id="p-reset">重置</button>
          </div>
        </div>
        <div class="row"><span>专注时长（分钟）</span><input type="number" id="p-work" min="1" max="120" step="5" value="${cfg.pomodoroWorkMin}"></div>
        <div class="row"><span>休息时长（分钟）</span><input type="number" id="p-break" min="1" max="60" step="5" value="${cfg.pomodoroBreakMin}"></div>
        <div class="row"><span>喝水提醒间隔（分钟）</span><input type="number" id="p-water" min="0" max="240" step="15" data-zero-label="已关闭" value="${cfg.waterReminderMin}"></div>
      </div>
    `;
    body.querySelector('#p-toggle')?.addEventListener('click', () => void emitEvt('pet-pomo-cmd', 'toggle'));
    body.querySelector('#p-reset')?.addEventListener('click', () => void emitEvt('pet-pomo-cmd', 'reset'));
    body.querySelector('#p-work')?.addEventListener('change', (e) => {
      void saveCfg({ pomodoroWorkMin: Math.max(1, Math.min(120, Number(e.target.value) || 25)) }, { rerender: false });
    });
    body.querySelector('#p-break')?.addEventListener('change', (e) => {
      void saveCfg({ pomodoroBreakMin: Math.max(1, Math.min(60, Number(e.target.value) || 5)) }, { rerender: false });
    });
    body.querySelector('#p-water')?.addEventListener('change', (e) => {
      const n = Number(e.target.value);
      void saveCfg({ waterReminderMin: Math.max(0, Math.min(240, Number.isFinite(n) ? n : 45)) }, { rerender: false });
    });
  } else if (activeTab === 'look') {
    body.innerHTML = `
      <div class="card">
        <div class="row">
          <span>键鼠配色主题</span>
          <select id="k-theme">
            <option value="default" ${cfg.theme === 'default' ? 'selected' : ''}>经典米白</option>
            <option value="retro" ${cfg.theme === 'retro' ? 'selected' : ''}>复古暖咖</option>
            <option value="obsidian" ${cfg.theme === 'obsidian' ? 'selected' : ''}>暗夜黑曜</option>
            <option value="sakura" ${cfg.theme === 'sakura' ? 'selected' : ''}>樱花粉</option>
            <option value="matcha" ${cfg.theme === 'matcha' ? 'selected' : ''}>抹茶青</option>
            <option value="glacier" ${cfg.theme === 'glacier' ? 'selected' : ''}>冰川蓝</option>
            <option value="lavender" ${cfg.theme === 'lavender' ? 'selected' : ''}>薰衣草紫</option>
            <option value="cyber" ${cfg.theme === 'cyber' ? 'selected' : ''}>赛博霓虹</option>
          </select>
        </div>
        <div class="row"><span>WPM 狂暴火焰特效</span><input type="checkbox" id="k-wpm" ${cfg.wpmEffectsEnabled ? 'checked' : ''}></div>
        <div class="row"><span>主动定时冒泡说话</span><input type="checkbox" id="k-bubble" ${cfg.proactiveBubbleEnabled !== false ? 'checked' : ''}></div>
        <div class="row"><span>冒泡间隔（分钟）</span><input type="number" id="k-bubble-min" min="1" max="120" step="1" value="${cfg.proactiveBubbleIntervalMin ?? 10}"></div>
        <div class="row"><span>互动彩蛋</span><div style="display:flex;gap:6px;"><button class="btn" id="k-bubble-now">立即冒泡</button><button class="btn primary" id="k-fish">喂小鱼干 🐟</button></div></div>
      </div>
    `;
    const bindChk = (sel, key) => {
      body.querySelector(sel)?.addEventListener('change', (e) => void saveCfg({ [key]: e.target.checked }));
    };
    bindChk('#k-wpm', 'wpmEffectsEnabled');
    bindChk('#k-bubble', 'proactiveBubbleEnabled');
    body.querySelector('#k-bubble-min')?.addEventListener('change', (e) => {
      void saveCfg({ proactiveBubbleIntervalMin: Math.max(1, Math.min(120, Number(e.target.value) || 10)) }, { rerender: false });
    });
    body.querySelector('#k-theme')?.addEventListener('change', (e) => void saveCfg({ theme: e.target.value }));
    body.querySelector('#k-bubble-now')?.addEventListener('click', () => void invokeCmd('trigger_proactive_bubble'));
    body.querySelector('#k-fish')?.addEventListener('click', () => void invokeCmd('trigger_feed_fish'));
  } else {
    const presetCount = (cfg.customBreedPresets || []).length;
    body.innerHTML = `
      <div class="card">
        <div class="row">
          <span>导入自定义按键音 (.wav/.mp3)</span>
          <input type="file" id="c-audio" accept="audio/*" style="max-width:170px">
        </div>
        <div class="row">
          <span>导入自定义猫咪 JSON</span>
          <input type="file" id="c-breed" accept=".json" style="max-width:170px">
        </div>
        <div class="row">
          <span class="muted">已保存预设：${presetCount} 个</span>
          <div style="display:flex;gap:6px;">
            ${presetCount > 0 ? '<button class="btn" id="c-clear-breeds">清空预设</button>' : ''}
            <button class="btn" id="c-clear-audio">恢复默认音效</button>
          </div>
        </div>
      </div>
    `;
    body.querySelector('#c-audio')?.addEventListener('change', async (e) => {
      const file = e.target.files?.[0];
      if (!file) return;
      if (file.size > 2 * 1024 * 1024) {
        showToast('自定义音频文件不能超过 2 MB', 'error');
        e.target.value = '';
        return;
      }
      const reader = new FileReader();
      reader.onload = () => {
        void emitEvt('pet-custom-audio', { name: file.name, dataUrl: reader.result });
      };
      reader.readAsDataURL(file);
    });
    body.querySelector('#c-clear-audio')?.addEventListener('click', () => void emitEvt('pet-custom-audio', null));
    body.querySelector('#c-clear-breeds')?.addEventListener('click', () => void saveCfg({ customBreedPresets: [] }));
    body.querySelector('#c-breed')?.addEventListener('change', async (e) => {
      const file = e.target.files?.[0];
      if (!file) return;
      try {
        const json = JSON.parse(await file.text());
        const list = Array.isArray(json) ? json : [json];
        await saveCfg({ customBreedPresets: [...(cfg.customBreedPresets || []), ...list] });
        showToast(`已导入 ${list.length} 个猫咪预设`);
      } catch {
        showToast('猫咪 JSON 格式无效，请检查文件内容', 'error');
      }
    });
  }
}

async function init() {
  if (isTauri) {
    const st = await invokeCmd('get_settings_state');
    if (st?.settings) settings = { ...DEFAULT_SETTINGS, ...st.settings };
    appVersion = st?.version || '';
    try {
      const last = await invokeCmd('get_update_status');
      if (last) upd = { ...upd, kind: last.available ? 'available' : 'latest', info: last };
    } catch {}
    petHidden = Boolean(await invokeCmd('pet_hidden'));
    autostart = Boolean(await invokeCmd('autostart_enabled'));
    cfg = { ...DEFAULT_CFG, ...(await invokeCmd('get_enhancements_config')) };
    stats = (await invokeCmd('get_daily_stats')) || stats;

    await listenEvt('pet-settings', (next) => {
      if (next) settings = { ...DEFAULT_SETTINGS, ...next };
      if (activeTab === 'settings' && Date.now() >= suppressRerenderUntil) renderBody();
    });
    await listenEvt('pet-stats', (next) => {
      stats = next || stats;
      if (activeTab === 'stats') renderBody();
    });
    await listenEvt('pet-enhancements', (next) => {
      cfg = { ...DEFAULT_CFG, ...next };
      if (activeTab !== 'wheel' && Date.now() >= suppressRerenderUntil) renderBody();
    });
    await listenEvt('pet-update-available', (info) => {
      if (!info?.available || ['downloading', 'downloaded', 'installing'].includes(upd.kind)) return;
      upd = { ...upd, kind: 'available', info };
      renderUpdateCard();
    });
    await listenEvt('update-progress', (p) => {
      if (upd.kind !== 'downloading' || !p) return;
      upd.percent = typeof p.percent === 'number' ? p.percent : null;
      upd.downloaded = Number(p.downloaded) || 0;
      const bar = document.getElementById('upd-bar');
      const pct = document.getElementById('upd-pct');
      if (bar) bar.style.width = `${upd.percent ?? 0}%`;
      if (pct) pct.textContent = progressText();
    });
    await listenEvt('pet-panel-tab', (tab) => {
      if (tab && ['settings', 'stats', 'pomo', 'look', 'custom', 'wheel'].includes(tab)) {
        activeTab = tab;
        renderShell();
      }
    });
  }
  renderShell();
}

void init();

import { initPrompt } from './chat-prompt.js';
import { isTauri, invokeCmd, listenEvt, isLocalAiBase } from './shared.js';

const STORAGE_HISTORY_KEY = 'clack-clack.ai.history';

const PRESETS = {
  deepseek: { base: 'https://api.deepseek.com/v1', model: 'deepseek-chat' },
  qwen: { base: 'https://dashscope.aliyuncs.com/compatible-mode/v1', model: 'qwen-plus' },
  openai: { base: 'https://api.openai.com/v1', model: 'gpt-4o-mini' },
  ollama: { base: 'http://localhost:11434/v1', model: 'qwen2.5:7b' },
};

let cfg = {
  aiApiBase: 'https://api.openai.com/v1',
  aiApiKey: '',
  aiModel: 'gpt-4o-mini',
  aiSystemPrompt: '你是一只陪伴用户办公的桌面小猫，说话简洁温暖、有帮助，偶尔带一点可爱的猫猫语气。',
};

let history = [];
let pending = null;
let promptBox;


function showErrorNotice(message) {
  let notice = document.getElementById('chat-error-notice');
  if (!notice) {
    notice = document.createElement('div');
    notice.id = 'chat-error-notice';
    Object.assign(notice.style, {
      position: 'fixed', bottom: '16px', left: '50%', transform: 'translateX(-50%)',
      zIndex: '9999', padding: '10px 14px', borderRadius: '10px', color: '#fff',
      background: 'rgba(150, 45, 45, .94)', fontSize: '13px', maxWidth: '90%',
    });
    document.body.appendChild(notice);
  }
  notice.textContent = message;
  notice.hidden = false;
  clearTimeout(notice._hideTimer);
  notice._hideTimer = setTimeout(() => { notice.hidden = true; }, 5000);
}

function loadHistory() {
  try {
    const raw = localStorage.getItem(STORAGE_HISTORY_KEY);
    const parsed = raw ? JSON.parse(raw) : [];
    history = Array.isArray(parsed) ? parsed.slice(-30) : [];
  } catch {
    history = [];
  }
}

function saveHistory() {
  try {
    localStorage.setItem(STORAGE_HISTORY_KEY, JSON.stringify(history.slice(-30)));
  } catch {
    // ignore
  }
}

function syncSettingsFields() {
  const baseEl = document.getElementById('ai-base');
  const keyEl = document.getElementById('ai-key');
  const modelEl = document.getElementById('ai-model');
  const sysEl = document.getElementById('ai-sys');
  if (baseEl) baseEl.value = cfg.aiApiBase || '';
  if (keyEl) keyEl.value = cfg.aiApiKey || '';
  if (modelEl) modelEl.value = cfg.aiModel || '';
  if (sysEl) sysEl.value = cfg.aiSystemPrompt || '';
  promptBox.setModel(cfg.aiModel || '未配置');
}

function renderMessages(thinking = false) {
  const box = document.getElementById('chat-messages');
  if (!box) return;
  if (history.length === 0 && !thinking) {
    box.innerHTML =
      '<div class="chat-empty">喵呜~ 我是你的桌面小猫助手！<br/>你可以问我代码、写作、翻译或日常问题。<br/>点击输入框下方的模型名称，即可配置 API Key。</div>';
    return;
  }
  box.innerHTML = '';
  for (const m of history) {
    const row = document.createElement('div');
    row.className = `msg-row ${m.role === 'user' ? 'user' : m.error ? 'assistant error' : 'assistant'}`;
    const bubble = document.createElement('div');
    bubble.className = 'msg-bubble';
    bubble.textContent = m.content;
    row.appendChild(bubble);
    box.appendChild(row);
  }
  if (thinking) {
    const row = document.createElement('div');
    row.className = 'msg-row assistant';
    const bubble = document.createElement('div');
    bubble.className = 'msg-bubble typing-bubble';
    bubble.setAttribute('role', 'status');
    bubble.setAttribute('aria-label', '小猫正在思考中');
    bubble.innerHTML = '<span class="typing-dot" aria-hidden="true"></span><span class="typing-dot" aria-hidden="true"></span><span class="typing-dot" aria-hidden="true"></span><span class="sr-only">小猫正在思考中…</span>';
    row.appendChild(bubble);
    box.appendChild(row);
  }
  box.scrollTop = box.scrollHeight;
}

function stopReply() {
  if (!pending) return;
  pending = null;
  promptBox.finish(true);
  renderMessages();
}

function setSettingsOpen(open) {
  document.getElementById('ai-settings-drawer').classList.toggle('open', open);
  promptBox.setExpanded(open);
}

async function sendMessage() {
  if (pending) return;
  const input = document.getElementById('chat-input');
  const text = (input?.value || '').trim();
  if (!text) return;

  const isLocal = isLocalAiBase(cfg.aiApiBase);
  if (!isLocal && !(cfg.aiApiKey || '').trim()) {
    setSettingsOpen(true);
    history.push({ role: 'assistant', content: '请先在上方填入大模型 API Key 并点击「保存配置」。', error: true });
    renderMessages();
    return;
  }

  const request = {};
  pending = request;
  promptBox.start();
  history.push({ role: 'user', content: text });
  saveHistory();
  renderMessages(true);

  try {
    const context = history
      .filter((m) => !m.error && (m.role === 'user' || m.role === 'assistant'))
      .slice(-12)
      .map((m) => ({ role: m.role, content: m.content }));
    const reply = isTauri
      ? await invokeCmd('ai_chat_complete', { messages: context })
      : '（浏览器预览模式无法直接调用系统 WinHTTP，请在桌面端运行）';
    if (pending !== request) return;
    history.push({ role: 'assistant', content: reply || '（空回复）' });
  } catch (err) {
    if (pending !== request) return;
    history.push({ role: 'assistant', content: String(err || '请求失败'), error: true });
  } finally {
    if (pending === request) {
      pending = null;
      promptBox.finish(false, history.at(-1)?.error);
      saveHistory();
      renderMessages(false);
    }
  }
}

async function init() {
  loadHistory();
  renderMessages();

  document.getElementById('btn-close')?.addEventListener('click', () => void invokeCmd('hide_chat_panel'));
  document.getElementById('btn-clear')?.addEventListener('click', () => {
    stopReply();
    history = [];
    saveHistory();
    renderMessages();
  });
  promptBox = initPrompt(document.querySelector('.u452'), {
    onSend: sendMessage,
    onStop: stopReply,
    onModel: () => {
      const open = !document.getElementById('ai-settings-drawer').classList.contains('open');
      setSettingsOpen(open);
      if (open) document.getElementById('ai-model').focus();
    },
    onError: showErrorNotice,
  });

  document.querySelectorAll('[data-preset]').forEach((btn) => {
    btn.addEventListener('click', () => {
      const p = PRESETS[btn.dataset.preset];
      if (!p) return;
      const baseEl = document.getElementById('ai-base');
      const modelEl = document.getElementById('ai-model');
      if (baseEl) baseEl.value = p.base;
      if (modelEl) modelEl.value = p.model;
    });
  });

  document.getElementById('btn-save-ai')?.addEventListener('click', async () => {
    const previous = cfg;
    const nextPatch = {
      aiApiBase: document.getElementById('ai-base')?.value.trim() || 'https://api.openai.com/v1',
      aiApiKey: document.getElementById('ai-key')?.value.trim() || '',
      aiModel: document.getElementById('ai-model')?.value.trim() || 'gpt-4o-mini',
      aiSystemPrompt: document.getElementById('ai-sys')?.value.trim() || cfg.aiSystemPrompt,
    };
    try {
      cfg = { ...cfg, ...nextPatch };
      if (isTauri) cfg = (await invokeCmd('patch_enhancements_config', { patch: nextPatch })) || cfg;
      syncSettingsFields();
      setSettingsOpen(false);
    } catch (error) {
      cfg = previous;
      syncSettingsFields();
      showErrorNotice(`配置保存失败，请检查磁盘空间或文件权限。${String(error || '').slice(0, 120)}`);
    }
  });

  if (isTauri) {
    const loadedCfg = await invokeCmd('get_enhancements_config');
    if (loadedCfg) cfg = { ...cfg, ...loadedCfg };
    syncSettingsFields();

    await listenEvt('pet-enhancements', (nextCfg) => {
      if (nextCfg) {
        cfg = { ...cfg, ...nextCfg };
        syncSettingsFields();
      }
    });
  } else {
    syncSettingsFields();
  }
}

void init();

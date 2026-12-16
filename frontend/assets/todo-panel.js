import { invokeCmd, escapeHtml } from './shared.js';

const STORAGE_KEY = 'meowkeys-todos-v1';
const CHECK_SVG =
  '<svg viewBox="0 0 24 24" width="11" height="11" fill="none" stroke="currentColor" stroke-width="3.2" stroke-linecap="round" stroke-linejoin="round"><path d="M5 12.5l4.5 4.5L19 7.5"/></svg>';
const DEL_SVG =
  '<svg viewBox="0 0 12 12" width="10" height="10" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round"><path d="M2 2l8 8M10 2l-8 8"/></svg>';

let filter = 'all';
let todos = loadTodos();

function loadTodos() {
  try {
    const raw = localStorage.getItem(STORAGE_KEY);
    if (raw) {
      const parsed = JSON.parse(raw);
      if (Array.isArray(parsed)) return parsed;
    }
  } catch {
    // ignore corrupted storage
  }
  return [
    { id: 't1', text: '梳理今日工作计划', done: false },
    { id: 't2', text: '专注一个番茄钟', done: false },
    { id: 't3', text: '记得喝水休息一下', done: false },
  ];
}

function saveTodos() {
  try {
    localStorage.setItem(STORAGE_KEY, JSON.stringify(todos));
  } catch {
    // ignore storage quota errors
  }
}

function updateCount() {
  const countEl = document.getElementById('todo-count');
  const clearBtn = document.getElementById('todo-clear');
  const remaining = todos.filter((t) => !t.done).length;
  const doneCount = todos.length - remaining;
  if (countEl) countEl.textContent = `${remaining} 项待办`;
  if (clearBtn) clearBtn.style.visibility = doneCount > 0 ? 'visible' : 'hidden';
}

function renderList() {
  const listEl = document.getElementById('todo-list');
  if (!listEl) return;
  updateCount();

  const visible = todos.filter((t) => {
    if (filter === 'active') return !t.done;
    if (filter === 'done') return t.done;
    return true;
  });

  if (visible.length === 0) {
    listEl.innerHTML = `<div class="todo-empty">${
      todos.length === 0 ? '暂无待办，在上方添加一条吧' : '当前筛选下没有待办'
    }</div>`;
    return;
  }

  const wrap = document.createElement('div');
  wrap.className = 'ck';

  for (const item of visible) {
    const row = document.createElement('div');
    row.className = `ck-row${item.done ? ' on' : ''}`;
    row.dataset.id = item.id;
    row.innerHTML = `<b class="ck-box">${CHECK_SVG}</b><span class="ck-text">${escapeHtml(item.text)}</span><button type="button" class="ck-del" title="删除" aria-label="删除">${DEL_SVG}</button>`;

    row.addEventListener('click', (e) => {
      if (e.target.closest('.ck-del')) return;
      item.done = !item.done;
      saveTodos();
      updateCount();
      row.classList.toggle('on', item.done);
      row.animate(
        [
          { transform: 'none' },
          { transform: 'translateX(5px)' },
          { transform: 'translateX(-2px)' },
          { transform: 'none' },
        ],
        { duration: 450, easing: 'ease-out' },
      );
      if (filter !== 'all') {
        setTimeout(renderList, 380);
      }
    });

    row.querySelector('.ck-del')?.addEventListener('click', (e) => {
      e.stopPropagation();
      todos = todos.filter((t) => t.id !== item.id);
      saveTodos();
      renderList();
    });

    wrap.appendChild(row);
  }

  listEl.replaceChildren(wrap);
}

function init() {
  document.getElementById('btn-close')?.addEventListener('click', () => {
    void invokeCmd('hide_todo_panel');
  });

  const form = document.getElementById('todo-form');
  const input = document.getElementById('todo-input');
  form?.addEventListener('submit', (e) => {
    e.preventDefault();
    const text = input?.value.trim();
    if (!text) return;
    todos.unshift({ id: `t-${Date.now()}`, text, done: false });
    saveTodos();
    if (input) input.value = '';
    if (filter === 'done') {
      filter = 'all';
      document.querySelectorAll('.todo-filter-btn').forEach((b) => {
        b.classList.toggle('active', b.dataset.filter === 'all');
      });
    }
    renderList();
  });

  document.querySelectorAll('.todo-filter-btn').forEach((btn) => {
    btn.addEventListener('click', () => {
      filter = btn.dataset.filter || 'all';
      document.querySelectorAll('.todo-filter-btn').forEach((b) => {
        b.classList.toggle('active', b === btn);
      });
      renderList();
    });
  });

  document.getElementById('todo-clear')?.addEventListener('click', () => {
    todos = todos.filter((t) => !t.done);
    saveTodos();
    renderList();
  });

  renderList();
}

init();

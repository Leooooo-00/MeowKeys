/* MeowKeys v1.0.2 — Ink Switch（墨水开关）
 * 把页面中所有 <input type="checkbox"> 自动升级为 DawnUI「Ink Switch」动效开关。
 * - 保留原生 input（视觉隐藏但仍可聚焦/键盘切换），原有 id、change 监听、.checked 读写全部不变；
 * - 状态完全由 input:checked 驱动，代码里直接改 .checked 也会同步动画；
 * - MutationObserver 监听后续 innerHTML 重新渲染的面板，自动升级新出现的复选框。
 * 尺寸：在容器上设置 --ink-h（轨道高度，默认 22px），其余尺寸按原版 106×48 等比换算。
 */
(() => {
  if (window.__mkInkSwitch) return;
  window.__mkInkSwitch = true;

  const CSS = `
.mk-ink { --ink-h: 22px; position: relative; display: inline-flex; flex: none; align-items: center; cursor: pointer; font-size: var(--ink-h); line-height: 0; vertical-align: middle; -webkit-tap-highlight-color: transparent; }
.mk-ink > input[type='checkbox'] { position: absolute; inset: 0; width: 100%; height: 100%; margin: 0; padding: 0; opacity: 0; cursor: pointer; z-index: 2; appearance: none; -webkit-appearance: none; }
.mk-ink > input[type='checkbox']:disabled { cursor: not-allowed; }
.mk-ink .ink { position: relative; display: block; width: 2.2083em; height: 1em; border-radius: .5em; background: #1f1f1f; overflow: hidden; isolation: isolate; box-shadow: inset 0 .0417em .1042em rgba(0, 0, 0, .6); }
.mk-ink .ink-k {
  position: absolute; top: .1042em; left: .1042em; width: .7917em; height: .7917em; border-radius: 50%; display: grid; place-items: center;
  background: var(--switch-thumb, #171717); box-shadow: 0 .0417em .125em rgba(0, 0, 0, .5);
  transition: left .65s cubic-bezier(.5, 1.4, .5, 1) var(--ink-delay, 0s), background .35s var(--ink-delay, 0s), width .2s;
}
.mk-ink .ink-k::before {
  content: ""; position: absolute; left: 50%; top: 50%; width: 5em; height: 5em; margin: -2.5em 0 0 -2.5em; border-radius: 50%;
  background: var(--switch-fill, #f2f2f2); z-index: -1; transform: scale(0); transition: transform .75s cubic-bezier(.6, 0, .3, 1) var(--ink-delay, 0s);
}
.mk-ink .ink-k i { display: block; width: .2708em; height: .2708em; border-radius: 50%; background: #fff; }
.mk-ink .ink-dot2 { position: absolute; right: .4167em; top: .4583em; width: .0833em; height: .0833em; min-width: 2px; min-height: 2px; border-radius: 50%; background: var(--switch-off-dot, #444); transition: right .6s var(--ink-delay, 0s), background .6s var(--ink-delay, 0s); }
.mk-ink > input:checked + .ink .ink-k { left: 1.3125em; background: var(--switch-thumb, #111); }
.mk-ink > input:checked + .ink .ink-k::before { transform: scale(1); }
.mk-ink > input:checked + .ink .ink-dot2 { right: 1.7083em; background: var(--switch-on-dot, #bbb); }
.mk-ink > input:focus-visible + .ink { outline: 2px solid rgba(120, 160, 255, .85); outline-offset: 2px; }
.mk-ink > input:disabled + .ink { opacity: .45; }
.mk-ink > input:not(:disabled):active + .ink .ink-k { width: .9em; }
.mk-ink > input:checked:not(:disabled):active + .ink .ink-k { left: 1.2em; }
.mk-ink.mk-ink-init .ink-k, .mk-ink.mk-ink-init .ink-k::before, .mk-ink.mk-ink-init .ink-dot2 { transition: none !important; }
/* 面板重绘时：先摆到切换前的状态，再接着播放动画 */
.mk-ink.mk-ink-from-on .ink-k { left: 1.3125em !important; background: var(--switch-thumb, #111) !important; }
.mk-ink.mk-ink-from-on .ink-k::before { transform: scale(1) !important; }
.mk-ink.mk-ink-from-on .ink-dot2 { right: 1.7083em !important; background: var(--switch-on-dot, #bbb) !important; }
.mk-ink.mk-ink-from-off .ink-k { left: .1042em !important; background: var(--switch-thumb, #171717) !important; }
.mk-ink.mk-ink-from-off .ink-k::before { transform: scale(0) !important; }
.mk-ink.mk-ink-from-off .ink-dot2 { right: .4167em !important; background: var(--switch-off-dot, #444) !important; }
`;

  // 最长过渡时长（ms），用于判断重绘时动画是否仍在进行
  const ANIM_MS = 800;
  // id -> { to: 切换后的状态, start: 用户切换的时间 }
  const recent = new Map();
  document.addEventListener('change', (e) => {
    const t = e.target;
    if (t instanceof HTMLInputElement && t.type === 'checkbox' && t.id) {
      recent.set(t.id, { to: t.checked, start: performance.now() });
    }
  }, true);

  const injectStyle = () => {
    if (document.getElementById('mk-ink-style')) return;
    const st = document.createElement('style');
    st.id = 'mk-ink-style';
    st.textContent = CSS;
    (document.head || document.documentElement).appendChild(st);
  };

  const upgrade = (input) => {
    if (!(input instanceof HTMLInputElement) || input.type !== 'checkbox') return;
    if (input.dataset.inkSwitch === '1' || input.hasAttribute('data-no-ink')) return;
    if (input.parentElement && input.parentElement.classList.contains('mk-ink')) return;
    input.dataset.inkSwitch = '1';
    input.setAttribute('role', 'switch');

    const wrap = document.createElement('label');
    wrap.className = 'mk-ink mk-ink-init';
    if (input.title) wrap.title = input.title;
    const ink = document.createElement('span');
    ink.className = 'ink';
    ink.setAttribute('aria-hidden', 'true');
    ink.innerHTML = '<b class="ink-dot2"></b><span class="ink-k"><i></i></span>';

    input.parentNode.insertBefore(wrap, input);
    wrap.appendChild(input);
    wrap.appendChild(ink);

    // 若该开关刚被用户切换、面板随即重绘，则从切换前状态接着播放剩余动画
    const rec = input.id ? recent.get(input.id) : null;
    const elapsed = rec ? performance.now() - rec.start : Infinity;
    if (rec && elapsed < ANIM_MS && rec.to === input.checked) {
      wrap.classList.add(rec.to ? 'mk-ink-from-off' : 'mk-ink-from-on');
      void wrap.offsetWidth; // 提交起始状态
      wrap.style.setProperty('--ink-delay', `${-Math.round(elapsed)}ms`);
      wrap.classList.remove('mk-ink-init', 'mk-ink-from-off', 'mk-ink-from-on');
      setTimeout(() => wrap.style.removeProperty('--ink-delay'), ANIM_MS);
      return;
    }
    // 普通首次渲染：不播放动画，避免已开启的开关“晕墨”闪一下
    void wrap.offsetWidth;
    wrap.classList.remove('mk-ink-init');
  };

  const scan = (root) => {
    if (!root || root.nodeType !== 1) return;
    if (root.matches && root.matches("input[type='checkbox']")) upgrade(root);
    root.querySelectorAll && root.querySelectorAll("input[type='checkbox']").forEach(upgrade);
  };

  const start = () => {
    injectStyle();
    scan(document.body);
    new MutationObserver((muts) => {
      for (const m of muts) for (const n of m.addedNodes) scan(n);
    }).observe(document.body, { childList: true, subtree: true });
  };

  if (document.body) start();
  else document.addEventListener('DOMContentLoaded', start, { once: true });
})();

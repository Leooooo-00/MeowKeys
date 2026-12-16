// Lucian UX/UI Prompt #452 · MIT License (c) 2026 Seokwoooo · https://lucianlabs.dev/uxui-prompt/#452
export function initPrompt(root, { onSend, onStop, onModel, onError }) {
  const q = function (s) { return root.querySelector(s); };
  const box = q('.u452-box'), ta = q('.u452-ta'), send = q('.u452-send'), md = q('.u452-md'), mv = q('.u452-mv'), live = q('.u452-live');
  const motion = matchMedia('(prefers-reduced-motion: reduce)');
  const T = { send: '发送', stop: '停止接收回复', gen: '正在生成回复', done: '回复完成', stopped: '已停止接收回复', model: '配置模型，当前为 ' };
  const LH = 24, MAX = 4 * 24;
  let gen = false, ready = false;

  function grow() {
    const h0 = ta.offsetHeight;
    ta.style.transition = 'none';
    ta.style.height = '0px';
    const sh = ta.scrollHeight, h = Math.max(LH, Math.min(MAX, sh));
    ta.style.height = h0 + 'px';
    void ta.offsetHeight;
    ta.style.transition = '';
    ta.style.height = h + 'px';
    ta.style.overflowY = sh > MAX ? 'auto' : 'hidden';
  }
  function bump(k) {
    if (motion.matches || !send.animate) return;
    send.animate([{ transform: 'scale(1)' }, { transform: 'scale(' + k + ')', offset: .35 }, { transform: 'scale(1.06)', offset: .7 }, { transform: 'scale(1)' }], { duration: 460, easing: 'ease-out' });
  }
  function sync() {
    const can = !!ta.value.trim();
    if (can && !ready && !gen) bump(.86);
    ready = can;
    send.setAttribute('aria-disabled', gen || can ? 'false' : 'true');
    send.setAttribute('aria-label', gen ? T.stop : T.send);
  }
  function fly(text) {
    if (motion.matches) return;
    const f = document.createElement('div');
    f.className = 'u452-fly';
    f.textContent = text;
    f.style.left = (box.offsetLeft + ta.offsetLeft) + 'px';
    f.style.top = (box.offsetTop + ta.offsetTop) + 'px';
    f.style.width = ta.clientWidth + 'px';
    f.style.height = ta.clientHeight + 'px';
    f.setAttribute('aria-hidden', 'true');
    root.appendChild(f);
    f.scrollTop = ta.scrollTop;
    const a = f.animate([{ opacity: 1, transform: 'none', filter: 'blur(0)' }, { opacity: 0, transform: 'translateY(-22px) scale(.97)', filter: 'blur(3px)' }], { duration: 420, easing: 'cubic-bezier(.3,.6,.3,1)', fill: 'forwards' });
    a.onfinish = function () { f.remove(); };
  }
  function finish(stopped, failed) {
    if (!gen) return;
    gen = false;
    root.classList.remove('is-gen');
    bump(.9);
    sync();
    live.textContent = stopped ? T.stopped : failed ? "请求失败" : T.done;
  }
  function start() {
    fly(ta.value);
    ta.value = '';
    grow();
    gen = true;
    root.classList.add('is-gen');
    bump(.82);
    sync();
    live.textContent = T.gen;
  }
  ta.addEventListener('input', function () { grow(); sync(); });
  ta.addEventListener('keydown', function (e) {
    if (e.isComposing || e.keyCode === 229) return;
    if (e.key === 'Enter' && !e.shiftKey) { e.preventDefault(); if (!gen) onSend(); }
  });
  root.addEventListener('keydown', (e) => {
    if (e.key === 'Escape' && gen && !e.isComposing && e.keyCode !== 229) { e.preventDefault(); e.stopPropagation(); onStop(); }
  });
  send.addEventListener('click', () => gen ? onStop() : onSend());
  box.addEventListener('mousedown', function (e) { if (e.target === box) { e.preventDefault(); ta.focus({ preventScroll: true }); } });
  function fitModel(b) {
    b = b || mv.querySelector('b:not(.is-out)');
    if (b) mv.style.width = Math.ceil(b.scrollWidth + 1) + 'px';
  }
  md.addEventListener('click', onModel);
  function setModel(name) {
    md.title = T.model + name;
    md.setAttribute('aria-label', md.title);
    const old = mv.querySelector('b:not(.is-out)');
    if (old?.textContent === name) return;
    const nb = document.createElement('b');
    nb.textContent = name;
    nb.className = 'is-in';
    mv.appendChild(nb);
    fitModel(nb);
    void nb.offsetWidth;
    nb.className = '';
    if (old) { old.className = 'is-out'; setTimeout(function () { old.remove(); }, motion.matches ? 0 : 500); }
  }
  fitModel();
  if (document.fonts && document.fonts.ready) document.fonts.ready.then(function () { if (root.isConnected) fitModel(); });
  sync();

  const file = q('input[type=file]');
  q('.u452-add').addEventListener('click', () => file.click());
  file.addEventListener('change', async () => {
    const selected = file.files[0];
    file.value = '';
    if (!selected) return;
    if (selected.size > 256 * 1024) return onError('请选择 256 KB 以内的文本文件。');
    try {
      const text = await selected.text();
      if (text.includes('\0')) throw new Error();
      ta.value += (ta.value ? '\n' : '') + text;
      grow();
      sync();
      ta.focus();
      ta.setSelectionRange(ta.value.length, ta.value.length);
    } catch {
      onError('无法读取文件，请选择 UTF-8 文本文件。');
    }
  });
  let width = ta.clientWidth;
  new ResizeObserver(() => {
    if (width === ta.clientWidth) return;
    width = ta.clientWidth;
    grow();
  }).observe(ta);
  return { start, finish, setModel, setExpanded: open => md.setAttribute('aria-expanded', String(open)) };
}

// Lucian UX/UI Prompt #463 · MIT License (c) 2026 Seokwoooo · https://lucianlabs.dev/uxui-prompt/#463
export function createDial(input) {
  const root = input.closest('.u463');
  const kb = root.querySelector('.u463-kb');
  const dial = root.querySelector('.u463-dial');
  const vb = root.querySelector('.u463-v');
  const mute = root.querySelector('.u463-mute');
  const reduce = matchMedia('(prefers-reduced-motion: reduce)');
  const min = Number(input.min), max = Number(input.max);
  const A0 = -135, step = 270 / (max - min);
  const angle = v => A0 + (v - min) * step;
  let value = input.valueAsNumber, muted = false;
  let ang = angle(value), vel = 0, target = ang, raf = 0, drag = null, snappy = false;
  kb.setAttribute('aria-valuemin', min);
  kb.setAttribute('aria-valuemax', max);
  root.querySelectorAll('.u463-mm').forEach((el,i) => el.textContent = i ? max : min);

  // Label ten intervals while keeping the original one-percent resolution.
  const ticks = Array.from({length:11}, (_, i) => {
    const t = document.createElement('i');
    t.className = 'u463-tk' + (i % 5 === 0 ? ' is-big' : '');
    t.style.setProperty('--u463-a', (A0 + i * 27) + 'deg');
    dial.prepend(t);
    return t;
  });
  function lights() {
    const level = (value - min) * 10 / (max - min);
    ticks.forEach((t,i) => {
      t.classList.toggle('is-on', i < level);
      t.classList.toggle('is-cur', i === Math.round(level));
    });
    root.dataset.w = muted || !value ? '0' : value <= 30 ? '1' : value <= 70 ? '2' : '3';
    kb.setAttribute('aria-valuenow', value);
    kb.setAttribute('aria-valuetext', (muted ? '静音，' : '') + value + '%');
    if (mute) {
      mute.title = muted ? '取消静音' : '静音';
      mute.setAttribute('aria-pressed', String(muted));
    }
  }
  function roll(dir) {
    var all = vb.querySelectorAll('span'), old = all[all.length - 1], s = document.createElement('span');
    for (var i = 0; i < all.length - 1; i++) all[i].remove();
    s.textContent = value + '%';
    vb.appendChild(s);
    if (reduce.matches || !s.animate) { if (old) old.remove(); return; }
    s.animate([{ transform: 'translateY(' + (dir * 22) + 'px)', opacity: 0 }, { transform: 'none', opacity: 1 }], { duration: 300, easing: 'cubic-bezier(.34,1.5,.64,1)' });
    if (old) old.animate([{ transform: 'none', opacity: 1 }, { transform: 'translateY(' + (-dir * 22) + 'px)', opacity: 0 }], { duration: 200, easing: 'ease-in', fill: 'forwards' }).onfinish = function () { old.remove(); };
  }
  function paint() { kb.style.setProperty('--u463-ang', ang.toFixed(2) + 'deg'); }
  function frame() {
    raf = 0;
    if (!root.isConnected) return;
    var k = snappy ? 1100 : 340, c = snappy ? 60 : 19;
    for (var i = 0; i < 4; i++) { var a = k * (target - ang) - c * vel; vel += a / 240; ang += vel / 240; }
    paint();
    if (Math.abs(target - ang) < 0.02 && Math.abs(vel) < 0.05) { ang = target; vel = 0; paint(); return; }
    raf = requestAnimationFrame(frame);
  }
  function go(t, fast) {
    target = t; snappy = !!fast;
    if (reduce.matches) { ang = t; vel = 0; paint(); return; }
    if (!raf) raf = requestAnimationFrame(frame);
  }
  function detent(raw) {
    var n = Math.round((raw - A0) / step), c = A0 + n * step, off = (raw - c) / (step / 2);
    var m = Math.sign(off) * Math.pow(Math.abs(off), 2.4);
    return { n: n, a: c + m * step / 2 };
  }
  function angleAt(e) {
    const r = kb.getBoundingClientRect();
    const x = e.clientX - r.left - r.width / 2;
    const y = e.clientY - r.top - r.height / 2;
    // Near the axle a single pixel can otherwise flip the angle 180 degrees.
    return Math.hypot(x,y) < 8 ? null : Math.atan2(x,-y) * 180 / Math.PI;
  }

  function setValue(v, notify) {
    const next = Math.max(min, Math.min(max, Math.round(v)));
    if (next === value) return false;
    const dir = next > value ? 1 : -1;
    input.value = value = next;
    if (notify && mute && value > 0) muted = false;
    lights();
    roll(dir);
    if (notify) input.dispatchEvent(new Event('input', {bubbles:true}));
    return true;
  }
  const commit = () => input.dispatchEvent(new Event('change', {bubbles:true}));
  kb.addEventListener('pointerdown', e => {
    if (drag || e.button !== 0) return;
    kb.focus({preventScroll:true});
    kb.setPointerCapture(e.pointerId);
    const last = angleAt(e);
    drag = {id:e.pointerId, last, raw:angle(value), start:value,
      linear:last === null, x:e.clientX, y:e.clientY};
  });
  kb.addEventListener('pointermove', e => {
    if (drag?.id !== e.pointerId) return;
    let d;
    if (drag.linear) {
      d = (e.clientX - drag.x + drag.y - e.clientY) * step / 2;
      drag.x = e.clientX;
      drag.y = e.clientY;
    } else {
      const a = angleAt(e);
      const last = drag.last;
      drag.last = a;
      if (last === null || a === null) return;
      d = a - last;
      if (d > 180) d -= 360;
      else if (d < -180) d += 360;
    }
    drag.raw = Math.max(A0 - 24, Math.min(-A0 + 24, drag.raw + d));
    const raw = drag.raw < A0 ? A0 + (drag.raw - A0) * .3 : drag.raw > -A0 ? -A0 + (drag.raw + A0) * .3 : drag.raw;
    const dt = detent(Math.max(A0, Math.min(-A0, raw)));
    setValue(min + dt.n, true);
    go(raw < A0 || raw > -A0 ? raw : dt.a, true);
  });
  function up(e) {
    if (drag?.id !== e.pointerId) return;
    const changed = drag.start !== value;
    drag = null;
    go(angle(value), false);
    if (changed) commit();
  }
  for (const type of ['pointerup','pointercancel','lostpointercapture']) kb.addEventListener(type,up);

  function adjust(v) {
    if (drag || !setValue(v,true)) return;
    go(angle(value),false);
    commit();
  }
  kb.addEventListener('keydown', e => {
    const keys = {ArrowUp:value+1, ArrowRight:value+1, ArrowDown:value-1, ArrowLeft:value-1,
      PageUp:value+2, PageDown:value-2, Home:min, End:max};
    if (!Object.hasOwn(keys,e.key)) return;
    e.preventDefault();
    adjust(keys[e.key]);
  });
  if (!mute) root.addEventListener('wheel', e => {
    e.preventDefault();
    e.stopPropagation();
    if (e.deltaY) adjust(value - Math.sign(e.deltaY));
  }, {passive:false});
  vb.appendChild(document.createElement('span')).textContent = value + '%';
  lights();
  paint();
  return (v, isMuted = false) => {
    if (drag) return;
    const changedMute = muted !== isMuted;
    muted = isMuted;
    if (setValue(v,false)) go(angle(value),false);
    else if (changedMute) lights();
  };
}

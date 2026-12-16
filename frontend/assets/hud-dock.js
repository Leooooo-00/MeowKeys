/* Lucian UX/UI Prompt #208 · MIT License (c) 2026 Seokwoooo · https://lucianlabs.dev/uxui-prompt/#208 */

export function initHudDock(root, items) {
  const dk = root.querySelector('.u208-dk');
  if (!dk) return { refreshTip: () => {} };

  const rm = window.matchMedia('(prefers-reduced-motion: reduce)').matches;
  const BASE_S = 1 / 1.35;
  const MAX_S = 1.0;
  const FOCUS_S = 0.95;
  const SPREAD = 68;
  const GAP = 4;

  let mx = null;
  let fi = -1;
  let raf = 0;

  const entries = items.map((item) => {
    const b = document.createElement('button');
    b.type = 'button';
    b.className = 'u208-a';
    b.id = item.id;
    b.setAttribute('aria-label', item.ariaLabel || item.label);
    if (item.title) b.title = item.title;
    b.innerHTML = item.html;
    b.addEventListener('click', () => {
      b.classList.remove('is-hop');
      void b.offsetWidth;
      b.classList.add('is-hop');
      if (item.markRunning) b.classList.add('is-run');
    });
    b.addEventListener('focus', () => {
      mx = null;
      fi = entries.findIndex((e) => e.el === b);
      run();
    });
    b.addEventListener('blur', () => {
      fi = -1;
      run();
    });
    dk.appendChild(b);
    return { el: b, s: BASE_S, baseW: 60, center: 0 };
  });

  // Measure native peak widths once, then compute resting centers at BASE_S
  requestAnimationFrame(() => {
    let totalW = 0;
    entries.forEach((a, i) => {
      a.baseW = a.el.offsetWidth || 60;
      a.el.style.setProperty('--bw', `${a.baseW}px`);
      totalW += a.baseW * BASE_S + (i > 0 ? GAP : 0);
    });
    let cur = -totalW / 2;
    entries.forEach((a) => {
      const restW = a.baseW * BASE_S;
      a.center = cur + restW / 2;
      cur += restW + GAP;
    });
  });

  function frame() {
    raf = 0;
    if (!root.isConnected) return;
    let busy = false;

    entries.forEach((a, i) => {
      let tg = BASE_S;
      if (mx !== null) {
        const d = (mx - a.center) / SPREAD;
        tg = BASE_S + (MAX_S - BASE_S) * Math.exp(-d * d * 1.6);
      } else if (fi === i) {
        tg = FOCUS_S;
      }
      a.s += (tg - a.s) * (rm ? 1 : 0.28);
      if (Math.abs(tg - a.s) > 0.002) busy = true;
      else a.s = tg;
      const lift = ((a.s - BASE_S) / (MAX_S - BASE_S)) * 5;
      a.el.style.setProperty('--s', a.s.toFixed(4));
      a.el.style.setProperty('--lift', `${lift.toFixed(2)}px`);
    });

    if (busy) raf = requestAnimationFrame(frame);
  }

  function run() {
    if (!raf) raf = requestAnimationFrame(frame);
  }

  dk.addEventListener('pointermove', (e) => {
    const rr = root.getBoundingClientRect();
    mx = e.clientX - (rr.left + rr.width / 2);
    run();
  });

  dk.addEventListener('pointerleave', () => {
    mx = null;
    run();
  });

  return { refreshTip: () => {} };
}

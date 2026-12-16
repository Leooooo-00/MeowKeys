/* DawnUI · 02 Instant · Tilt Slider adapted for MeowKeys (Apple-harmonized) */
(() => {
  if (window.__mkTiltSlider) return;
  window.__mkTiltSlider = true;

  const CSS = `
.mk-ts {
  position: relative; display: inline-block; width: 132px; height: 24px;
  vertical-align: middle; flex-shrink: 0; cursor: grab;
  touch-action: none; user-select: none; -webkit-user-select: none;
}
.mk-ts.is-active { cursor: grabbing; }
.mk-ts > input[type='range'] {
  position: absolute; inset: 0; width: 100%; height: 100%; margin: 0; padding: 0;
  opacity: 0; pointer-events: none; appearance: none; -webkit-appearance: none;
}
.mk-ts-track {
  position: absolute; left: 0; right: 0; top: 50%; transform: translateY(-50%);
  height: 5px; border-radius: 999px; background: rgba(120, 120, 128, 0.22);
  overflow: hidden; pointer-events: none;
}
.mk-ts-track i { display: block; height: 100%; background: var(--apple-primary, #0066cc); border-radius: 999px; }
.mk-ts-th { position: absolute; left: 0; top: 50%; pointer-events: none; }
.mk-ts-th::before {
  content: ""; position: absolute; left: -9px; top: -9px; width: 18px; height: 18px;
  border-radius: 50%; background: #ffffff;
  box-shadow: 0 2px 6px rgba(0, 0, 0, 0.24), 0 0 0 0.5px rgba(0, 0, 0, 0.08);
  transition: transform 140ms ease;
}
.mk-ts:hover .mk-ts-th::before,
.mk-ts.is-active .mk-ts-th::before { transform: scale(1.08); }
.mk-ts > input[type='range']:focus-visible ~ .mk-ts-th::before {
  outline: 2px solid var(--apple-focus, #0071e3); outline-offset: 2px;
}
.mk-ts-bub {
  position: absolute; left: 0; bottom: 16px; min-width: 34px; padding: 3px 7px;
  border-radius: 8px; text-align: center; background: #1d1d1f; color: #ffffff;
  font-size: 11px; font-weight: 600; font-variant-numeric: tabular-nums; white-space: nowrap;
  box-shadow: 0 4px 12px rgba(0, 0, 0, 0.18); transform-origin: 50% 140%;
  opacity: 0; pointer-events: none; transition: opacity 160ms ease; z-index: 20;
}
.mk-ts-bub::after {
  content: ""; position: absolute; left: 50%; bottom: -4px; margin-left: -4px;
  border: 4px solid transparent; border-top-color: #1d1d1f; border-bottom: 0;
}
.mk-ts:hover .mk-ts-bub,
.mk-ts.is-active .mk-ts-bub,
.mk-ts:focus-within .mk-ts-bub { opacity: 1; }
@media (prefers-reduced-motion: reduce) {
  .mk-ts-th::before, .mk-ts-bub { transition: none !important; }
}
`;

  const injectStyle = () => {
    if (document.getElementById('mk-ts-style')) return;
    const st = document.createElement('style');
    st.id = 'mk-ts-style';
    st.textContent = CSS;
    (document.head || document.documentElement).appendChild(st);
  };

  const reduce = matchMedia('(prefers-reduced-motion: reduce)');
  const TRACK_W = 132;

  const formatVal = (input, val) => {
    if (input.id === 's-scale' || (input.step && Number(input.step) < 1)) {
      return `${Number(val).toFixed(2)}x`;
    }
    if (input.id === 's-kvol' || input.id === 's-mvol') {
      return `${Math.round(val)}%`;
    }
    return String(Math.round(val));
  };

  const upgrade = (input) => {
    if (!(input instanceof HTMLInputElement) || input.type !== 'range') return;
    if (input.hidden || input.dataset.tiltSlider === '1' || input.hasAttribute('data-no-tilt')) return;
    if (input.parentElement && input.parentElement.classList.contains('mk-ts')) return;
    input.dataset.tiltSlider = '1';

    const wrap = document.createElement('span');
    wrap.className = 'mk-ts';
    wrap.tabIndex = -1;

    const track = document.createElement('span');
    track.className = 'mk-ts-track';
    const fill = document.createElement('i');
    track.appendChild(fill);

    const th = document.createElement('span');
    th.className = 'mk-ts-th';
    const bub = document.createElement('span');
    bub.className = 'mk-ts-bub';
    th.appendChild(bub);

    input.parentNode.insertBefore(wrap, input);
    wrap.appendChild(input);
    wrap.appendChild(track);
    wrap.appendChild(th);

    const getRatio = () => {
      const min = Number(input.min || 0);
      const max = Number(input.max || 100);
      const val = Number(input.value || 0);
      return max > min ? Math.max(0, Math.min(1, (val - min) / (max - min))) : 0;
    };

    let x = getRatio();
    let tg = x;
    let v = 0;
    let raf = 0;
    let last = 0;
    let drag = null;

    const paint = (rot = 0) => {
      const w = wrap.clientWidth || TRACK_W;
      const clamped = Math.max(0, Math.min(1, x));
      const px = clamped * w;
      th.style.transform = `translateX(${px.toFixed(2)}px)`;
      fill.style.width = `${px.toFixed(2)}px`;
      bub.style.transform = `translateX(-50%) rotate(${rot.toFixed(2)}deg)`;
      bub.textContent = formatVal(input, Number(input.value || 0));
    };

    const stepAnim = (now) => {
      raf = 0;
      if (!wrap.isConnected) return;
      const t = now / 1000;
      const dt = Math.min(0.05, Math.max(0.001, t - (last || t)));
      last = t;
      v += ((tg - x) * 180 - v * 16) * dt;
      x += v * dt;
      const rot = Math.max(-28, Math.min(28, -v * 36));
      if (Math.abs(tg - x) < 0.0005 && Math.abs(v) < 0.002) {
        x = tg;
        v = 0;
        paint(0);
        return;
      }
      paint(rot);
      raf = requestAnimationFrame(stepAnim);
    };

    const drive = (snap = false) => {
      tg = getRatio();
      if (snap || reduce.matches) {
        if (raf) {
          cancelAnimationFrame(raf);
          raf = 0;
        }
        x = tg;
        v = 0;
        paint(0);
        return;
      }
      if (!raf) {
        last = performance.now() / 1000;
        raf = requestAnimationFrame(stepAnim);
      }
    };

    const applyClientX = (clientX) => {
      const rect = wrap.getBoundingClientRect();
      const ratio = Math.max(0, Math.min(1, (clientX - rect.left) / Math.max(1, rect.width)));
      const min = Number(input.min || 0);
      const max = Number(input.max || 100);
      const stepVal = Number(input.step || 1);
      const raw = min + ratio * (max - min);
      const snapped = min + Math.round((raw - min) / stepVal) * stepVal;
      const decimals = (String(stepVal).split('.')[1] || '').length;
      const clamped = Math.max(min, Math.min(max, Number(snapped.toFixed(decimals))));
      if (String(clamped) !== String(input.value)) {
        input.value = String(clamped);
        input.dispatchEvent(new Event('input', { bubbles: true }));
      }
    };

    wrap.addEventListener('mousedown', (e) => e.preventDefault());
    wrap.addEventListener('dragstart', (e) => e.preventDefault());

    wrap.addEventListener('pointerdown', (e) => {
      if (e.button !== 0 || input.disabled) return;
      e.preventDefault();
      wrap.setPointerCapture?.(e.pointerId);
      wrap.classList.add('is-active');
      const scrollEl = wrap.closest('.body');
      const lockedTop = scrollEl ? scrollEl.scrollTop : 0;
      const keepScroll = scrollEl
        ? () => {
            if (scrollEl.scrollTop !== lockedTop) scrollEl.scrollTop = lockedTop;
          }
        : null;
      if (scrollEl && keepScroll) scrollEl.addEventListener('scroll', keepScroll);
      drag = { id: e.pointerId, startVal: input.value, scrollEl, keepScroll };
      applyClientX(e.clientX);
    });

    wrap.addEventListener('pointermove', (e) => {
      if (!drag || drag.id !== e.pointerId) return;
      e.preventDefault();
      applyClientX(e.clientX);
    });

    const endDrag = (e) => {
      if (!drag || drag.id !== e.pointerId) return;
      const changed = drag.startVal !== input.value;
      if (drag.scrollEl && drag.keepScroll) {
        drag.scrollEl.removeEventListener('scroll', drag.keepScroll);
      }
      drag = null;
      wrap.classList.remove('is-active');
      if (changed) {
        input.dispatchEvent(new Event('change', { bubbles: true }));
      }
    };

    wrap.addEventListener('pointerup', endDrag);
    wrap.addEventListener('pointercancel', endDrag);
    wrap.addEventListener('lostpointercapture', endDrag);

    input.addEventListener('input', () => drive(false));
    input.addEventListener('change', () => drive(false));
    input.addEventListener('mk-tilt-sync', () => drive(true));

    paint(0);
  };

  window.__mkTiltSync = (input) => {
    if (input instanceof HTMLElement) {
      input.dispatchEvent(new Event('mk-tilt-sync'));
    }
  };

  const scan = (root) => {
    if (!root || root.nodeType !== 1) return;
    if (root.matches && root.matches("input[type='range']")) upgrade(root);
    root.querySelectorAll && root.querySelectorAll("input[type='range']").forEach(upgrade);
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

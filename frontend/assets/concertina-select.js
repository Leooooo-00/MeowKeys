/* DawnUI · 03 Mechanisms · Concertina Menu adapted for MeowKeys <select> (Apple-harmonized) */
(() => {
  if (window.__mkConcertinaSelect) return;
  window.__mkConcertinaSelect = true;

  const TAU = Math.PI * 2;
  const D2R = Math.PI / 180;
  const clamp = (x, a = 0, b = 1) => Math.max(a, Math.min(b, x));

  class Spring {
    constructor(v = 0, response = 0.45, damping = 0.82) {
      this.v = this.t = v;
      this.vel = 0;
      this.tune(response, damping);
    }
    tune(response, damping) {
      this.k = (TAU / response) ** 2;
      this.c = (2 * damping * TAU) / response;
      return this;
    }
    to(t, vel) {
      this.t = t;
      if (vel !== undefined) this.vel = vel;
      return this;
    }
    jump(v) {
      this.v = this.t = v;
      this.vel = 0;
      return this;
    }
    step(dt) {
      if (this.v === this.t && this.vel === 0) return this.v;
      const n = Math.max(1, Math.ceil(dt * 240));
      const h = dt / n;
      for (let i = 0; i < n; i++) {
        this.vel += (-this.k * (this.v - this.t) - this.c * this.vel) * h;
        this.v += this.vel * h;
      }
      if (Math.abs(this.v - this.t) < 2e-4 && Math.abs(this.vel) < 2e-3) {
        this.v = this.t;
        this.vel = 0;
      }
      return this.v;
    }
    get rest() {
      return this.v === this.t && this.vel === 0;
    }
  }

  const CSS = `
.mk-cm-hd {
  display: inline-flex; align-items: center; justify-content: space-between; gap: 6px;
  min-height: 28px; min-width: 86px; max-width: 210px; padding: 4px 8px 4px 10px;
  border-radius: var(--radius-sm, 8px);
  background: var(--apple-parchment, #f5f5f7);
  border: 1px solid var(--apple-hairline, rgba(0, 0, 0, 0.08));
  color: var(--apple-ink, #1d1d1f);
  font-family: inherit; font-size: 12px; font-weight: 400; line-height: 1.25;
  cursor: pointer; user-select: none; vertical-align: middle;
  transition: background 150ms ease, border-color 150ms ease, transform 120ms ease;
}
.mk-cm-hd:hover { background: #efeff3; border-color: rgba(0, 0, 0, 0.14); }
.mk-cm-hd:active { transform: scale(0.97); }
.mk-cm-hd:focus-visible { outline: 2px solid var(--apple-focus, #0071e3); outline-offset: 2px; }
.mk-cm-l { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.mk-cm-ch {
  display: grid; place-items: center; flex: none; color: var(--apple-muted, #6e6e73);
  transform-origin: center;
}
.mk-cm-pop {
  position: fixed; z-index: 9000; pointer-events: none;
  border-radius: 10px;
}
.mk-cm-pop.is-open { pointer-events: auto; }
.mk-cm-pop.is-scroll {
  max-height: 224px; overflow-y: auto; overflow-x: hidden;
  box-shadow: 0 10px 28px rgba(0, 0, 0, 0.14), 0 0 0 1px rgba(0, 0, 0, 0.08);
  background: rgba(255, 255, 255, 0.96);
}
.mk-cm-stage { position: relative; width: 100%; }
.mk-cm-p {
  position: absolute; left: 0; top: 0; width: 100%; height: 28px;
  display: flex; align-items: center; justify-content: space-between; gap: 6px;
  padding: 0 10px; overflow: hidden; cursor: pointer;
  transform-origin: 50% 0;
  background: #ffffff;
  color: var(--apple-ink, #1d1d1f);
  font-family: var(--apple-font, inherit); font-size: 12px; font-weight: 400;
  box-shadow: inset 0 1px 0 rgba(0, 0, 0, 0.06), 0 0 0 0.5px rgba(0, 0, 0, 0.06);
  user-select: none;
}
.mk-cm-p:first-child { border-radius: 9px 9px 0 0; }
.mk-cm-p:last-child { border-radius: 0 0 9px 9px; }
.mk-cm-p:only-child { border-radius: 9px; }
.mk-cm-p.is-odd { background: #f7f7f9; }
.mk-cm-p.hov { background: #ffffff; }
.mk-cm-p.is-sel { color: var(--apple-primary, #0066cc); font-weight: 600; }
.mk-cm-pt { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.mk-cm-chk { flex: none; width: 12px; height: 12px; opacity: 0; color: var(--apple-primary, #0066cc); }
.mk-cm-p.is-sel .mk-cm-chk { opacity: 1; }
.mk-cm-sh { position: absolute; inset: 0; background: #000000; opacity: 0; pointer-events: none; }
`;

  const CHEVRON_SVG =
    '<svg viewBox="0 0 24 24" width="12" height="12" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round"><path d="M6 9.5l6 6 6-6"/></svg>';
  const CHECK_SVG =
    '<svg class="mk-cm-chk" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.6" stroke-linecap="round" stroke-linejoin="round"><path d="M5 12.5l4.5 4.5L19 7.5"/></svg>';

  const injectStyle = () => {
    if (document.getElementById('mk-cm-style')) return;
    const st = document.createElement('style');
    st.id = 'mk-cm-style';
    st.textContent = CSS;
    (document.head || document.documentElement).appendChild(st);
  };

  const reduce = matchMedia('(prefers-reduced-motion: reduce)');
  const PH = 28;
  let activeMenu = null;

  const closeActive = (except = null) => {
    if (activeMenu && activeMenu !== except) {
      activeMenu.close();
    }
  };

  document.addEventListener('pointerdown', (e) => {
    if (!activeMenu) return;
    if (activeMenu.contains(e.target)) return;
    activeMenu.close();
  });
  document.addEventListener('keydown', (e) => {
    if (e.key === 'Escape' && activeMenu) {
      activeMenu.close();
    }
  });
  window.addEventListener('resize', () => closeActive());

  const upgrade = (select) => {
    if (!(select instanceof HTMLSelectElement)) return;
    if (select.dataset.cmUpgraded === '1' || select.hasAttribute('data-no-cm')) return;
    select.dataset.cmUpgraded = '1';
    select.style.display = 'none';

    const hd = document.createElement('button');
    hd.type = 'button';
    hd.className = 'mk-cm-hd';
    hd.setAttribute('aria-haspopup', 'listbox');
    hd.setAttribute('aria-expanded', 'false');
    if (select.getAttribute('aria-label')) {
      hd.setAttribute('aria-label', select.getAttribute('aria-label'));
    }

    const labelEl = document.createElement('span');
    labelEl.className = 'mk-cm-l';
    const chEl = document.createElement('span');
    chEl.className = 'mk-cm-ch';
    chEl.innerHTML = CHEVRON_SVG;
    hd.append(labelEl, chEl);
    select.parentNode.insertBefore(hd, select.nextSibling);

    const syncLabel = () => {
      const opt = select.selectedOptions?.[0] || select.options[select.selectedIndex] || select.options[0];
      labelEl.textContent = opt ? opt.textContent : '';
    };
    syncLabel();

    let pop = null;
    let stage = null;
    let panels = [];
    let shs = [];
    let lifts = [];
    let open = false;
    let hov = -1;
    let raf = 0;
    let last = 0;
    let scrollParent = null;
    let openAbove = false;
    let shownH = 0;
    const f = new Spring(0, 0.45, 0.82);

    const destroyPop = () => {
      if (scrollParent) {
        scrollParent.removeEventListener('scroll', onParentScroll);
        scrollParent = null;
      }
      if (pop) {
        pop.remove();
        pop = null;
        stage = null;
        panels = [];
        shs = [];
        lifts = [];
      }
      if (activeMenu === controller) activeMenu = null;
    };

    const positionPop = () => {
      if (!pop) return;
      const r = hd.getBoundingClientRect();
      if (scrollParent) {
        const sr = scrollParent.getBoundingClientRect();
        if (r.bottom < sr.top || r.top > sr.bottom) {
          controller.close();
          return;
        }
      }
      const popW = Math.max(Math.round(r.width), 124);
      const left = Math.max(8, Math.min(window.innerWidth - popW - 8, r.left));
      const top = openAbove ? r.top - shownH - 4 : r.bottom + 4;
      pop.style.left = `${left}px`;
      pop.style.top = `${top}px`;
      pop.style.width = `${popW}px`;
    };

    const onParentScroll = () => positionPop();

    const buildPop = () => {
      destroyPop();
      const opts = Array.from(select.options);
      const count = opts.length;
      const isScroll = count > 8;
      const r = hd.getBoundingClientRect();
      const totalH = count * PH;
      shownH = isScroll ? Math.min(totalH, 224) : totalH;
      const spaceBelow = window.innerHeight - r.bottom - 10;
      openAbove = spaceBelow < shownH && r.top > spaceBelow;

      pop = document.createElement('div');
      pop.className = 'mk-cm-pop' + (isScroll ? ' is-scroll' : '');
      pop.setAttribute('role', 'listbox');

      stage = document.createElement('div');
      stage.className = 'mk-cm-stage';
      stage.style.height = `${totalH}px`;
      pop.appendChild(stage);

      panels = [];
      shs = [];
      lifts = [];
      opts.forEach((opt, i) => {
        const p = document.createElement('div');
        p.className = 'mk-cm-p' + (i % 2 ? ' is-odd' : '') + (opt.value === select.value ? ' is-sel' : '');
        p.setAttribute('role', 'option');
        p.setAttribute('aria-selected', String(opt.value === select.value));
        const txt = document.createElement('span');
        txt.className = 'mk-cm-pt';
        txt.textContent = opt.textContent;
        p.appendChild(txt);
        p.insertAdjacentHTML('beforeend', CHECK_SVG);
        const sh = document.createElement('i');
        sh.className = 'mk-cm-sh';
        p.appendChild(sh);

        p.addEventListener('pointerenter', () => {
          hov = i;
          startLoop();
        });
        p.addEventListener('pointerleave', () => {
          if (hov === i) hov = -1;
          startLoop();
        });
        p.addEventListener('pointerdown', (e) => {
          e.preventDefault();
          e.stopPropagation();
        });
        p.addEventListener('click', (e) => {
          e.stopPropagation();
          if (select.value !== opt.value) {
            select.value = opt.value;
            syncLabel();
            select.dispatchEvent(new Event('change', { bubbles: true }));
          }
          hd.animate([{ transform: 'translateY(2px)' }, { transform: 'none' }], {
            duration: 220,
            easing: 'ease-out',
          });
          controller.close();
        });

        stage.appendChild(p);
        panels.push(p);
        shs.push(sh);
        lifts.push(new Spring(0, 0.2, 0.72));
      });

      document.body.appendChild(pop);
      scrollParent = hd.closest('.body');
      positionPop();
      if (isScroll) {
        const selIdx = Math.max(0, select.selectedIndex);
        pop.scrollTop = Math.max(0, selIdx * PH - 84);
      }
      if (scrollParent) scrollParent.addEventListener('scroll', onParentScroll, { passive: true });
    };

    const paintFrame = (dt) => {
      const v = reduce.matches ? f.t : f.step(dt);
      if (reduce.matches) f.jump(f.t);
      const a = (1 - clamp(v, 0, 1.08)) * 86;
      const cs = Math.cos(a * D2R);
      chEl.style.transform = `rotate(${(v * 180).toFixed(1)}deg)`;

      let allRest = f.rest;
      if (pop) {
        pop.classList.toggle('is-open', open && v > 0.35);
        if (pop.classList.contains('is-scroll')) {
          pop.style.opacity = clamp(v * 6, 0, 1).toFixed(3);
        }
        panels.forEach((el, i) => {
          const liftSpring = lifts[i];
          liftSpring.to(open && hov === i ? 1 : 0);
          const L = reduce.matches ? liftSpring.t : liftSpring.step(dt);
          if (reduce.matches) liftSpring.jump(liftSpring.t);
          if (!liftSpring.rest) allRest = false;
          const odd = i % 2;
          const tx = (L * 3).toFixed(2);
          el.style.transform = `translateY(${(i * PH * cs).toFixed(2)}px) perspective(320px) rotateX(${(odd ? -a : a).toFixed(2)}deg) translateX(${tx}px)`;
          const alpha = i === 0 ? clamp(v * 6, 0, 1) : clamp((v - 0.04) * 5, 0, 1);
          el.style.opacity = alpha.toFixed(3);
          shs[i].style.opacity = clamp((1 - clamp(v)) * (odd ? 0.42 : 0.16) + (odd ? 0.03 : 0) - L * 0.03, 0, 0.55).toFixed(3);
          el.classList.toggle('hov', L > 0.45);
        });
      }

      if (!open && (v < 0.03 || f.rest)) {
        destroyPop();
        return false;
      }
      return !allRest;
    };

    const tick = (now) => {
      raf = 0;
      if (!hd.isConnected) {
        destroyPop();
        return;
      }
      const t = now / 1000;
      const dt = Math.min(0.05, Math.max(0.001, t - (last || t)));
      last = t;
      if (paintFrame(dt)) {
        raf = requestAnimationFrame(tick);
      }
    };

    const startLoop = () => {
      if (!raf) {
        last = performance.now() / 1000;
        raf = requestAnimationFrame(tick);
      }
    };

    const controller = {
      contains(target) {
        return hd.contains(target) || (pop && pop.contains(target));
      },
      open() {
        closeActive(controller);
        activeMenu = controller;
        open = true;
        hov = -1;
        hd.setAttribute('aria-expanded', 'true');
        if (!pop) buildPop();
        f.to(1);
        startLoop();
      },
      close() {
        if (!open && !pop) return;
        open = false;
        hov = -1;
        hd.setAttribute('aria-expanded', 'false');
        f.to(0);
        startLoop();
      },
      sync: syncLabel,
    };

    hd.addEventListener('click', (e) => {
      e.stopPropagation();
      if (open) controller.close();
      else controller.open();
    });

    select.addEventListener('change', syncLabel);
    select.addEventListener('mk-cm-sync', syncLabel);
  };

  window.__mkConcertinaSync = (select) => {
    if (select instanceof HTMLElement) {
      select.dispatchEvent(new Event('mk-cm-sync'));
    }
  };

  const scan = (root) => {
    if (!root || root.nodeType !== 1) return;
    if (root.matches && root.matches('select')) upgrade(root);
    root.querySelectorAll && root.querySelectorAll('select').forEach(upgrade);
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

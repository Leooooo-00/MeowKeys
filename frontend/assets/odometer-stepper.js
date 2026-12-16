/* DawnUI · 01 Elastic · Odometer adapted for MeowKeys <input type="number"> (Apple-harmonized) */
(() => {
  if (window.__mkOdometerStepper) return;
  window.__mkOdometerStepper = true;

  const CSS = `
.mk-od {
  position: relative;
  display: inline-flex;
  align-items: center;
  justify-content: space-between;
  height: 32px;
  min-width: 110px;
  padding: 0 3px;
  gap: 4px;
  border-radius: 999px;
  background: var(--apple-parchment, #f5f5f7);
  box-shadow: inset 0 0 0 1px rgba(0, 0, 0, 0.08), 0 1px 2px rgba(0, 0, 0, 0.04);
  user-select: none;
  -webkit-user-select: none;
  flex-shrink: 0;
}
.mk-od > input[type='number'] {
  position: absolute;
  opacity: 0;
  width: 0;
  height: 0;
  margin: 0;
  padding: 0;
  border: 0;
  pointer-events: none;
}
.mk-od-btn {
  width: 26px;
  height: 26px;
  border-radius: 50%;
  border: 0;
  padding: 0;
  background: #ffffff;
  color: var(--apple-ink, #1d1d1f);
  box-shadow: 0 1px 3px rgba(0, 0, 0, 0.1), 0 0 0 0.5px rgba(0, 0, 0, 0.05);
  display: grid;
  place-items: center;
  cursor: pointer;
  flex-shrink: 0;
  transition: background 180ms ease, color 180ms ease, transform 180ms cubic-bezier(.34, 1.56, .64, 1), opacity 150ms ease;
}
.mk-od-btn:hover:not(:disabled) {
  color: var(--apple-primary, #0066cc);
}
.mk-od-btn.hit {
  background: var(--apple-primary, #0066cc);
  color: #ffffff;
  transform: scale(0.88);
}
.mk-od-btn:disabled {
  opacity: 0.36;
  cursor: default;
  pointer-events: none;
}
.mk-od-btn:focus-visible {
  outline: 2px solid var(--apple-focus, #0071e3);
  outline-offset: 1px;
}
.mk-od-center {
  position: relative;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  min-width: 38px;
  height: 24px;
  padding: 0 2px;
  cursor: text;
}
.mk-od-num {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  font-size: 14px;
  font-weight: 700;
  line-height: 20px;
  color: var(--apple-ink, #1d1d1f);
  font-variant-numeric: tabular-nums;
}
.mk-od-col {
  height: 20px;
  width: 9px;
  overflow: hidden;
  text-align: center;
  transition: width 240ms ease, opacity 180ms ease;
}
.mk-od-col.is-hidden {
  width: 0;
  opacity: 0;
}
.mk-od-col > span {
  display: flex;
  flex-direction: column;
  transition: transform 0.65s cubic-bezier(.3, 1.4, .5, 1);
  will-change: transform;
}
.mk-od-col > span > span {
  display: block;
  height: 20px;
  line-height: 20px;
}
.mk-od.is-init .mk-od-col > span,
.mk-od.is-init .mk-od-col {
  transition: none !important;
}
.mk-od-zero {
  display: none;
  font-size: 11.5px;
  font-weight: 600;
  color: var(--apple-muted, #6e6e73);
  white-space: nowrap;
}
.mk-od.is-zero .mk-od-num {
  display: none;
}
.mk-od.is-zero .mk-od-zero {
  display: inline-block;
}
.mk-od-edit {
  display: none;
  width: 40px;
  height: 22px;
  padding: 0 2px;
  border: 1px solid var(--apple-focus, #0071e3);
  border-radius: 6px;
  background: #ffffff;
  color: var(--apple-ink, #1d1d1f);
  font-family: inherit;
  font-size: 13px;
  font-weight: 700;
  text-align: center;
  font-variant-numeric: tabular-nums;
  outline: none;
}
.mk-od-center.is-editing .mk-od-num,
.mk-od-center.is-editing .mk-od-zero {
  display: none;
}
.mk-od-center.is-editing .mk-od-edit {
  display: block;
}
@media (prefers-reduced-motion: reduce) {
  .mk-od-btn,
  .mk-od-col,
  .mk-od-col > span {
    transition: none !important;
  }
}
`;

  const injectStyle = () => {
    if (document.getElementById('mk-od-style')) return;
    const st = document.createElement('style');
    st.id = 'mk-od-style';
    st.textContent = CSS;
    (document.head || document.documentElement).appendChild(st);
  };

  const ICON_MINUS =
    '<svg viewBox="0 0 24 24" width="12" height="12" fill="none" stroke="currentColor" stroke-width="2.5" stroke-linecap="round"><path d="M5 12h14"/></svg>';
  const ICON_PLUS =
    '<svg viewBox="0 0 24 24" width="12" height="12" fill="none" stroke="currentColor" stroke-width="2.5" stroke-linecap="round"><path d="M12 5v14M5 12h14"/></svg>';

  const DIGITS_HTML = Array.from({ length: 10 }, (_, d) => `<span>${d}</span>`).join('');
  const ROW_H = 20;

  const getBounds = (input) => {
    const min = input.min !== '' && Number.isFinite(Number(input.min)) ? Number(input.min) : 0;
    const max = input.max !== '' && Number.isFinite(Number(input.max)) ? Number(input.max) : 999;
    const step = input.step !== '' && Number(input.step) > 0 ? Number(input.step) : 1;
    return { min, max, step };
  };

  const clampVal = (val, min, max) => {
    const n = Math.round(Number(val));
    if (!Number.isFinite(n)) return min;
    return Math.max(min, Math.min(max, n));
  };

  const upgrade = (input) => {
    if (!(input instanceof HTMLInputElement) || input.type !== 'number') return;
    if (input.hidden || input.classList.contains('mk-od-edit')) return;
    if (input.dataset.odometer === '1' || input.hasAttribute('data-no-odometer')) return;
    if (input.parentElement && input.parentElement.classList.contains('mk-od')) return;
    input.dataset.odometer = '1';

    const { min, max, step } = getBounds(input);
    const zeroLabel = input.dataset.zeroLabel || '';
    const maxDigits = Math.max(2, String(Math.max(Math.abs(max), Math.abs(min))).length);

    const wrap = document.createElement('span');
    wrap.className = 'mk-od is-init';

    const btnMinus = document.createElement('button');
    btnMinus.type = 'button';
    btnMinus.className = 'mk-od-btn';
    btnMinus.setAttribute('aria-label', '减少');
    btnMinus.innerHTML = ICON_MINUS;

    const btnPlus = document.createElement('button');
    btnPlus.type = 'button';
    btnPlus.className = 'mk-od-btn';
    btnPlus.setAttribute('aria-label', '增加');
    btnPlus.innerHTML = ICON_PLUS;

    const center = document.createElement('span');
    center.className = 'mk-od-center';
    center.title = '点击可直接输入数值';

    const num = document.createElement('span');
    num.className = 'mk-od-num';
    num.setAttribute('aria-live', 'polite');

    const cols = [];
    for (let i = 0; i < maxDigits; i++) {
      const col = document.createElement('span');
      col.className = 'mk-od-col';
      const inner = document.createElement('span');
      inner.innerHTML = DIGITS_HTML;
      col.appendChild(inner);
      num.appendChild(col);
      cols.push({ col, inner });
    }

    const zeroSpan = document.createElement('span');
    zeroSpan.className = 'mk-od-zero';
    zeroSpan.textContent = zeroLabel;

    const editInput = document.createElement('input');
    editInput.type = 'text';
    editInput.inputMode = 'numeric';
    editInput.className = 'mk-od-edit';
    editInput.setAttribute('aria-label', '输入数值');

    center.appendChild(num);
    if (zeroLabel) center.appendChild(zeroSpan);
    center.appendChild(editInput);

    const parent = input.parentNode;
    parent.insertBefore(wrap, input);
    wrap.appendChild(btnMinus);
    wrap.appendChild(center);
    wrap.appendChild(btnPlus);
    wrap.appendChild(input);
    input.tabIndex = -1;

    let current = clampVal(input.value === '' ? min : input.value, min, max);
    input.value = String(current);

    const renderDigits = (val) => {
      const isZeroMode = Boolean(zeroLabel) && val === 0;
      wrap.classList.toggle('is-zero', isZeroMode);
      const str = String(Math.abs(val));
      const padded = str.padStart(maxDigits, '0');
      const leadHiddenCount = maxDigits - str.length;
      for (let i = 0; i < maxDigits; i++) {
        const d = Number(padded[i]) || 0;
        const hidden = i < leadHiddenCount;
        cols[i].col.classList.toggle('is-hidden', hidden);
        cols[i].inner.style.transform = `translateY(${-d * ROW_H}px)`;
      }
      btnMinus.disabled = val <= min;
      btnPlus.disabled = val >= max;
    };

    const flashBtn = (btn) => {
      btn.classList.remove('hit');
      void btn.offsetWidth;
      btn.classList.add('hit');
      clearTimeout(btn._hitTimer);
      btn._hitTimer = setTimeout(() => btn.classList.remove('hit'), 260);
    };

    const commit = (nextVal, emit = true) => {
      const clamped = clampVal(nextVal, min, max);
      const changed = clamped !== current;
      current = clamped;
      input.value = String(clamped);
      renderDigits(clamped);
      if (emit && changed) {
        input.dispatchEvent(new Event('change', { bubbles: true }));
      }
      return changed;
    };

    const stepBy = (dir) => {
      const next = clampVal(current + dir * step, min, max);
      if (next === current) return false;
      flashBtn(dir > 0 ? btnPlus : btnMinus);
      commit(next, true);
      return true;
    };

    // Initial position without transition, then enable smooth odometer rolls
    renderDigits(current);
    requestAnimationFrame(() => {
      wrap.classList.remove('is-init');
    });

    // Click & press-and-hold on - / + buttons
    const bindHold = (btn, dir) => {
      let holdTimer = null;
      let repeatTimer = null;
      const stopHold = () => {
        clearTimeout(holdTimer);
        clearInterval(repeatTimer);
        holdTimer = null;
        repeatTimer = null;
      };
      btn.addEventListener('pointerdown', (e) => {
        if (e.button !== 0 || btn.disabled) return;
        e.preventDefault();
        stepBy(dir);
        stopHold();
        holdTimer = setTimeout(() => {
          repeatTimer = setInterval(() => {
            if (!stepBy(dir)) stopHold();
          }, 95);
        }, 380);
      });
      btn.addEventListener('pointerup', stopHold);
      btn.addEventListener('pointercancel', stopHold);
      btn.addEventListener('pointerleave', stopHold);
      btn.addEventListener('keydown', (e) => {
        if (e.key === 'Enter' || e.key === ' ') {
          e.preventDefault();
          stepBy(dir);
        }
      });
    };

    bindHold(btnMinus, -1);
    bindHold(btnPlus, 1);

    // Mouse wheel stepping
    wrap.addEventListener(
      'wheel',
      (e) => {
        if (center.classList.contains('is-editing')) return;
        e.preventDefault();
        const dir = e.deltaY < 0 ? 1 : -1;
        stepBy(dir);
      },
      { passive: false },
    );

    // Click center digits to edit directly
    let editing = false;
    const finishEdit = (save) => {
      if (!editing) return;
      editing = false;
      center.classList.remove('is-editing');
      if (save) {
        const parsed = Number(editInput.value.trim());
        if (Number.isFinite(parsed)) {
          commit(parsed, true);
        }
      }
    };

    center.addEventListener('click', () => {
      if (editing) return;
      editing = true;
      editInput.value = String(current);
      center.classList.add('is-editing');
      editInput.focus();
      editInput.select();
    });

    editInput.addEventListener('keydown', (e) => {
      if (e.key === 'Enter') {
        e.preventDefault();
        finishEdit(true);
      } else if (e.key === 'Escape') {
        e.preventDefault();
        finishEdit(false);
      }
    });
    editInput.addEventListener('blur', () => finishEdit(true));

    input._mkOdSync = () => {
      current = clampVal(input.value === '' ? min : input.value, min, max);
      input.value = String(current);
      renderDigits(current);
    };
  };

  window.__mkOdometerSync = (input) => {
    input?._mkOdSync?.();
  };

  const scan = (root = document) => {
    if (!(root instanceof Element || root instanceof Document)) return;
    if (root instanceof HTMLInputElement && root.type === 'number') {
      upgrade(root);
      return;
    }
    root.querySelectorAll?.("input[type='number']").forEach(upgrade);
  };

  const boot = () => {
    injectStyle();
    scan(document);
    if (!document.body) return;
    const mo = new MutationObserver((muts) => {
      for (const m of muts) {
        for (const n of m.addedNodes) {
          if (n.nodeType === 1) scan(n);
        }
      }
    });
    mo.observe(document.body, { childList: true, subtree: true });
  };

  if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', boot, { once: true });
  } else {
    boot();
  }
})();

const sectors = document.querySelector('#sectors');
const items = document.querySelector('#items');
const title = document.querySelector('strong');
const hint = document.querySelector('small');
const wheel = document.querySelector('main');
const flow = document.querySelector('#flow');
const reduced = matchMedia('(prefers-reduced-motion: reduce)');
const turn = Math.PI * 2;
const shortest = a => Math.atan2(Math.sin(a), Math.cos(a));
let angle = 0, velocity = 0, target = 0, frame = 0, last = 0;
let selected = null, direction = null, settleTimer = 0;

function paint() {
  flow.style.transform = `rotate(${angle}rad)`;
}

// Analytic critically damped spring. Keep the current speed on retargeting
// instead of queueing transitions when the user sweeps across several apps.
function glide(now) {
  const dt = Math.min(.064, Math.max(0, (now - last) / 1000));
  last = now;
  const delta = shortest(angle - target);
  const rate = 31;
  const decay = Math.exp(-rate * dt);
  const impulse = velocity + rate * delta;
  angle = target + (delta + impulse * dt) * decay;
  velocity = (velocity - rate * impulse * dt) * decay;
  frame = 0;
  if (!reduced.matches && (Math.abs(shortest(target - angle)) > .001 || Math.abs(velocity) > .025)) {
    frame = requestAnimationFrame(glide);
  } else {
    angle = target;
    velocity = 0;
  }
  paint();
}

function aim(snap = false) {
  if (selected === null) return;
  const step = turn / windows.length;
  const center = selected * step;
  const offset = direction === null ? 0 : shortest(direction - center);
  // A slight pull near the boundary makes the highlight follow the hand
  // while still settling onto the selected sector.
  const pull = Math.min(step * .08, .065);
  target = center + Math.max(-pull, Math.min(pull, offset * .16));
  clearTimeout(settleTimer);
  if (target !== center && !reduced.matches) {
    settleTimer = setTimeout(() => {
      direction = null;
      aim();
    }, 65);
  }
  if (snap || reduced.matches) {
    cancelAnimationFrame(frame);
    frame = velocity = 0;
    angle = reduced.matches ? center : target;
    paint();
  } else if (!frame) {
    last = performance.now();
    frame = requestAnimationFrame(glide);
  }
}

function updateGlassLight([x, y]) {
  direction = Math.hypot(x, y) >= .32 ? Math.atan2(x, -y) : null;
  aim();
  wheel.style.setProperty('--light-x', (32 + x * 26) + '%');
  wheel.style.setProperty('--light-y', (18 + y * 16) + '%');
}
let windows = [];

function highlight(index) {
  const item = windows[index];
  const entering = selected === null;
  selected = item ? index : null;
  if (item) {
    aim(entering);
  } else {
    clearTimeout(settleTimer);
    cancelAnimationFrame(frame);
    frame = velocity = 0;
  }
  flow.classList.toggle('visible', Boolean(item));
  for (const group of [sectors, items]) {
    group.querySelector('.active')?.classList.remove('active');
    if (item) group.children[index].classList.add('active');
  }
  title.textContent = item?.title || (windows.length ? '移动选择' : '暂无窗口');
  hint.hidden = !item;
  hint.textContent = item?.current ? '当前窗口' : item ? '松开切换' : '';
}

function openWheel(entries) {
  selected = null;
  flow.style.transition = 'none';
  flow.classList.remove('visible');
  flow.getBoundingClientRect();
  flow.style.removeProperty('transition');
  flow.removeAttribute('d');
  updateGlassLight([0, 0]);
  windows = entries;
  items.replaceChildren();
  sectors.replaceChildren();
  const step = 2 * Math.PI / entries.length;
  const point = (angle, r) => [240 + Math.sin(angle) * r, 240 - Math.cos(angle) * r];
  entries.forEach((entry, i) => {
    const angle = i * step;
    const start = angle - step / 2;
    const end = angle + step / 2;
    const sector = document.createElementNS('http://www.w3.org/2000/svg', 'path');
    // The rounded inner edges face the floating center lens.
    const d = entries.length === 1
      ? 'M240 4a236 236 0 1 1 0 472a236 236 0 1 1 0-472 M240 132a108 108 0 1 0 0 216a108 108 0 1 0 0-216'
      : `M${point(start + .01, 236)} A236 236 0 0 1 ${point(end - .01, 236)}
         L${point(end - .018, 124)} Q${point(end - .018, 108)} ${point(end - .14, 108)}
         A108 108 0 0 0 ${point(start + .14, 108)}
         Q${point(start + .018, 108)} ${point(start + .018, 124)} Z`;
    sector.setAttribute('d', d);
    sectors.append(sector);
    if (i === 0) flow.setAttribute('d', d);

    const label = document.createElement('div');
    label.className = 'item';
    const [x, y] = point(angle, 162 + Math.max(0, Math.cos(angle)) * 7);
    label.style.left = x / 4.8 + '%';
    label.style.top = y / 4.8 + '%';
    label.style.width = Math.min(19, 152 / entries.length) + 'vmin';
    const icon = document.createElement('div');
    icon.className = 'icon';
    if (entry.icon) {
      const img = new Image();
      img.onload = () => {
        // One source pixel per screen pixel, including scaled monitors.
        img.style.width = img.naturalWidth / window.devicePixelRatio + 'px';
        img.style.height = img.naturalHeight / window.devicePixelRatio + 'px';
      };
      img.src = entry.icon;
      icon.append(img);
    } else {
      icon.textContent = (Array.from(entry.app || entry.title || '?')[0] || '?').toUpperCase();
    }
    const caption = document.createElement('div');
    caption.className = 'caption';
    caption.textContent = entry.title;
    label.append(icon, caption);
    items.append(label);
  });
  highlight(null);
}

function setTheme(dark) {
  document.documentElement.dataset.theme = dark ? 'dark' : 'light';
}

const api = window.__TAURI_INTERNALS__;
for (const [event, callback] of [['wheel-open', openWheel], ['wheel-hover', highlight], ['wheel-pointer', updateGlassLight], ['wheel-theme', setTheme]]) {
  await api.invoke('plugin:event|listen', {
    event, target: { kind: 'AnyLabel', label: 'wheel' }, handler: api.transformCallback(e => callback(e.payload)),
  });
}
await api.invoke('wheel_ready');

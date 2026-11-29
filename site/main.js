// Same paths as src/lib/icons.ts.
const ICONS = {
  car: '<path d="M4 16v-3.5l2-5h12l2 5V16z"/><path d="M4 12.5h16M7 16v2M17 16v2"/>',
  map: '<path d="M9 4L3.5 6v14L9 18l6 2 5.5-2V4L15 6z"/><path d="M9 4v14M15 6v14"/>',
  chart: '<path d="M4 20h16"/><path d="M7 16v-5M12 16V7M17 16v-8"/>',
  gauge: '<path d="M6.3 18.2a8 8 0 1 1 11.4 0"/><path d="M12 12.5l3.2-3.2"/><circle cx="12" cy="12.5" r="1.3"/>',
  bell: '<path d="M6 16V11a6 6 0 0 1 12 0v5l1.5 2h-15z"/><path d="M10 20a2 2 0 0 0 4 0"/>',
  sliders: '<path d="M4 7.5h9M18 7.5h2M4 16.5h3M11 16.5h9"/><circle cx="15.5" cy="7.5" r="2.2"/><circle cx="9" cy="16.5" r="2.2"/>',
  download: '<path d="M12 4v10M8 10l4 4 4-4"/><path d="M5 17v2a1 1 0 0 0 1 1h12a1 1 0 0 0 1-1v-2"/>',
};
const icon = (name) => `<svg viewBox="0 0 24 24" aria-hidden="true">${ICONS[name]}</svg>`;

// The tray ring, drawn like src-tauri/src/ring_icon.rs: 16-unit icon, radius 6, stroke 2.
const PALETTE = {
  dark: { track: 'rgba(255,255,255,.22)', normal: '#f2f0ea', charging: '#d6a14b', low: '#ff4f45', offline: '#8a8a8a' },
  light: { track: 'rgba(0,0,0,.16)', normal: '#1b1c1f', charging: '#b9822a', low: '#d8352b', offline: '#9a9a9a' },
};
const BOLT = '8.7,4.6 6,8.7 8,8.7 7.4,11.5 10,7.4 8,7.4';
const STAR = '8,4.2 8.95,7.05 11.8,8 8.95,8.95 8,11.8 7.05,8.95 4.2,8 7.05,7.05';
function ring({ soc, state = 'normal', style = 'ring', light = false }) {
  const p = PALETTE[light ? 'light' : 'dark'];
  const c = 2 * Math.PI * 6;
  const track = `<circle cx="8" cy="8" r="6" stroke="${p.track}" stroke-width="2"/>`;
  const arc = state === 'offline'
    ? `<circle cx="8" cy="8" r="6" stroke="${p.offline}" stroke-width="2" stroke-dasharray="2 2" transform="rotate(-90 8 8)"/>`
    : `<circle cx="8" cy="8" r="6" stroke="${p[state]}" stroke-width="2" stroke-dasharray="${(c * soc) / 100} ${c}" transform="rotate(-90 8 8)"/>`;
  let inner = '';
  if (style === 'ring' && state === 'charging') inner = `<polygon points="${BOLT}" fill="${p.charging}" stroke="none"/>`;
  if (style === 'heimdall') {
    const dot = state === 'offline' ? p.offline : state === 'low' ? p.low : p.charging;
    inner = `<polygon points="${STAR}" fill="${state === 'offline' ? p.offline : p.normal}" stroke="none"/><circle cx="8" cy="8" r=".65" fill="${dot}" stroke="none"/>`;
  }
  return `<svg viewBox="0 0 16 16" fill="none" stroke-linecap="butt" aria-hidden="true">${track}${arc}${inner}</svg>`;
}

// What the tray shows for each demo situation, worded like src-tauri/src/tray_summary.rs and alerts.rs.
const SCENES = {
  parked: { soc: 74, state: 'normal', tip: 'Mako · 74% · 348 km' },
  charging: { soc: 52, state: 'charging', tip: 'Mako · 52% · 11 kW · 2 h 30 min to 80%' },
  open: { soc: 74, state: 'normal', tip: 'Mako · 74% · 348 km', toast: ['Mako is unlocked', 'Parked for 10 minutes and still unlocked, front left window open.'] },
  low: { soc: 12, state: 'low', tip: 'Mako · 12% · 56 km', toast: ['Mako: washer fluid low', 'See the Sensors tab for details.'] },
  update: { soc: 74, state: 'normal', tip: 'Mako · 74% · 348 km', toast: ['', 'Open Heimdall or right-click the tray icon to install.'] },
  offline: { soc: 74, state: 'offline', tip: 'Mako · offline · 74%' },
};

const $ = (id) => document.getElementById(id);
const mobile = matchMedia('(max-width: 760px)');

// The page names the latest release; the demo's pretend update is the next minor one.
function showVersion(tag) {
  const [major, minor] = tag.replace(/^v/, '').split('.');
  $('ver').textContent = tag;
  SCENES.update.toast[0] = `Heimdall v${major}.${Number(minor) + 1}.0 is available`;
}
showVersion($('ver').textContent);
fetch('https://api.github.com/repos/HappyRave/Heimdall/releases/latest')
  .then((r) => (r.ok ? r.json() : Promise.reject(r.status)))
  .then((r) => showVersion(r.tag_name))
  .catch((e) => console.error('Latest release unknown, showing the built-in version:', e));

// ---------------- Desktop ----------------
const pop = $('pop');
const frame = $('popFrame');
const ringBtn = $('ring');
let scene = 'parked';

function tell(msg) {
  frame.contentWindow?.postMessage(`heimdall:${msg}`, location.origin);
}

function setOpen(open) {
  if (open === pop.classList.contains('open')) return;
  pop.classList.toggle('open', open);
  pop.setAttribute('aria-hidden', String(!open));
  ringBtn.classList.toggle('on', open);
  $('hint').classList.add('gone');
  ringBtn.querySelector('.pulse')?.remove();
  hideMenu();
  if (open) {
    tell('opened');
    frame.focus();
  } else {
    setTimeout(() => !pop.classList.contains('open') && tell('hiding'), 200);
  }
}

function showScene(name) {
  scene = name;
  const s = SCENES[name];
  $('ringIcon').innerHTML = ring(s);
  $('tip').textContent = s.tip;
  $('menuHead').textContent = s.tip;
  document.querySelectorAll('#scen button').forEach((b) => {
    b.classList.toggle('on', b.dataset.s === name);
    b.setAttribute('aria-checked', String(b.dataset.s === name));
  });
}

$('scen').addEventListener('click', (e) => {
  const b = e.target.closest('button');
  if (!b || b.dataset.s === scene) return;
  showScene(b.dataset.s);
  frame.src = `demo/?scenario=${b.dataset.s}`;
  frame.addEventListener('load', () => {
    if (!mobile.matches) setOpen(true);
    const t = SCENES[b.dataset.s].toast;
    if (t) setTimeout(() => toast(...t), 1200);
  }, { once: true });
});

ringBtn.addEventListener('click', () => setOpen(!pop.classList.contains('open')));
ringBtn.addEventListener('contextmenu', (e) => {
  e.preventDefault();
  setOpen(false);
  $('hint').classList.add('gone');
  $('menu').hidden = false;
});
function hideMenu() {
  $('menu').hidden = true;
}
$('menu').addEventListener('click', (e) => {
  const m = e.target.closest('button')?.dataset.m;
  if (!m) return;
  hideMenu();
  if (m === 'climate') setTimeout(() => toast('Mako: climate is on', 'Running at 22° · 30 min left'), 1500);
  else if (m === 'quit') toast('Nice try.', 'Heimdall keeps watch. It lives here now.');
  else setOpen(true);
});

document.addEventListener('mousedown', (e) => {
  if (!e.target.closest('#menu')) hideMenu();
  if (mobile.matches || e.target.closest('#pop, #ring, #scen, #menu, .toast')) return;
  setOpen(false);
});
document.addEventListener('keydown', (e) => e.key === 'Escape' && (setOpen(false), hideMenu()));
window.addEventListener('message', (e) => {
  if (e.origin === location.origin && e.data === 'heimdall:hide' && e.source === frame.contentWindow && !mobile.matches) setOpen(false);
});

function toast(title, body) {
  const t = document.createElement('div');
  t.className = 'toast';
  t.innerHTML = `<div class="from"><img src="icon.svg" alt="">Heimdall<button class="x" aria-label="Dismiss">✕</button></div><b></b><span></span>`;
  t.querySelector('b').textContent = title;
  t.querySelector('span').textContent = body;
  $('toasts').append(t);
  let timer;
  const dismiss = () => {
    t.classList.add('out');
    setTimeout(() => t.remove(), 300);
  };
  // Like Windows, a hovered notification stays until the pointer leaves.
  const arm = () => (timer = setTimeout(dismiss, 5200));
  t.addEventListener('mouseenter', () => clearTimeout(timer));
  t.addEventListener('mouseleave', arm);
  t.querySelector('.x').addEventListener('click', dismiss);
  arm();
}

function tick() {
  const d = new Date();
  $('clock').innerHTML = `${d.toLocaleTimeString('en-GB', { hour: '2-digit', minute: '2-digit' })}<br>${d.toLocaleDateString('en-GB')}`;
}
tick();
setInterval(tick, 15_000);
showScene('parked');

// ---------------- Feature windows ----------------
const TABS = { map: 1, history: 2, sensors: 3 };

// Opens a view inside a live popup the way a visitor would: by clicking its tab.
async function openView(f, view) {
  for (let i = 0; i < 80; i++) {
    const doc = f.contentDocument;
    const tabs = doc?.querySelectorAll('.tabs button');
    if (tabs?.length) {
      if (view === 'settings') doc.querySelector('button[title="Settings"]').click();
      else if (TABS[view]) tabs[TABS[view]].click();
      return true;
    }
    await new Promise((r) => setTimeout(r, 100));
  }
  console.error(`Demo popup never showed its tabs (${view})`);
  return false;
}

function live(scenario, view) {
  return `<div class="shot" data-scenario="${scenario}" data-view="${view}"><span class="wait">Starting the demo car…</span></div>`;
}

const trayStage = () => {
  const states = [
    { soc: 74, state: 'normal', cap: 'Normal' },
    { soc: 52, state: 'charging', cap: 'Charging' },
    { soc: 12, state: 'low', cap: 'Low' },
    { soc: 74, state: 'offline', cap: 'Offline' },
  ];
  const bar = (light, style = 'ring') =>
    `<div class="bar ${light ? 'light' : 'dark'}">${states.map((s) => `<figure>${ring({ ...s, light, style })}<figcaption>${s.cap}</figcaption></figure>`).join('')}</div>`;
  return `<div class="stage">${bar(false)}${bar(true)}${bar(false, 'heimdall')}
    <div class="tipdemo">Mako · 52% · 11 kW · 2 h 30 min to 80%</div>
    <div class="menudemo"><span>Mako · 74% · 348 km</span><span>Start climate</span><span>Lock</span><span>Flash lights</span><span>Open Heimdall</span></div></div>`;
};

const toastStage = () => {
  const t = (title, body) => `<div class="toast"><div class="from"><img src="icon.svg" alt="">Heimdall</div><b>${title}</b><span>${body}</span></div>`;
  return `<div class="stage">
    ${t('Mako is charged', '80% · 376 km · stopped at your 80% limit')}
    ${t('Mako is unlocked', 'Parked for 10 minutes and still unlocked, front left window open.')}
    ${t('Mako stopped charging at 62%', 'Charging stopped before your 80% limit. The charger reported a fault.')}
    ${t('Mako: climate is on', 'Running at 22° · 30 min left')}</div>`;
};

const FEATURES = [
  {
    title: 'Tray ring', icon: null, visual: trayStage,
    text: 'Your charge, always in sight: a live arc around the tray icon, matched to light and dark taskbars.',
    points: ['Gold with a bolt while charging, red when low, dashed when the car sleeps', 'Hover for charge, range or time to full', 'Right-click: climate, lock, flash, refresh, update'],
  },
  {
    title: 'Car', icon: 'car', visual: () => live('charging', 'main'),
    text: 'Battery, range and charging at a glance, and the remote controls you actually use.',
    points: ['Charging power and time to your limit', 'Climate with seat and steering-wheel heat presets', 'Departure timer, lock, flash lights, close windows'],
  },
  {
    title: 'Map', icon: 'map', visual: () => live('parked', 'map'),
    text: 'Where the car is parked and which way it faces, drawn locally from OpenFreeMap vector tiles.',
    points: ['Drag, scroll or double-click to zoom', 'One click hands the spot to Google Maps', 'Flash the lights to find it'],
  },
  {
    title: 'History', icon: 'chart', visual: () => live('parked', 'history'),
    text: 'Heimdall logs every reading to a local database, so you can see where the kWh went.',
    points: ['Energy used, day by day for a week', 'AC and DC sessions with peak power', 'Monthly kWh and cost, at your own price'],
  },
  {
    title: 'Sensors & health', icon: 'gauge', visual: () => live('parked', 'sensors'),
    text: 'Everything else the car knows, and the charging controls.',
    points: ['Charge limit, amp limit and charge timer', 'Outside, cabin and battery temperature over 24 h or 7 days', 'Doors, windows, tyres, fluids, 12V, next service'],
  },
  {
    title: 'Notifications', icon: 'bell', visual: toastStage,
    text: 'Windows tells you when something needs you, and stays quiet otherwise.',
    points: ['Charge finished, or stopped early', 'Parked unlocked or with a window open', 'Health warnings, climate on, app updates: each one can be turned off'],
  },
  {
    title: 'Settings', icon: 'sliders', visual: () => live('parked', 'settings'),
    text: 'Make it yours: refresh rate, theme, transparency, tray icon and which alerts you get.',
    points: ['Refresh every 10, 30 or 60 min, live while charging', 'Light, dark or system theme, see-through or solid', 'Starts with Windows, straight into the tray'],
  },
  {
    title: 'Signed updates', icon: 'download', visual: () => live('update', 'main'),
    text: 'New versions arrive from GitHub with a gold banner. Every one is checked against its signature first.',
    points: ['Install from the popup, the tray menu or Settings → About', 'Ed25519-signed, verified before it installs', 'Try it: press Install in the demo'],
  },
];

$('wins').innerHTML = FEATURES.map((f) => `
  <article class="win">
    <div class="tb">${f.icon ? icon(f.icon) : ring({ soc: 74 })}Heimdall — ${f.title}<span class="ctl" aria-hidden="true"><i>—</i><i>▢</i><i>✕</i></span></div>
    <div class="bd">${f.visual()}<div class="txt"><h3>${f.title}</h3><p>${f.text}</p><ul>${f.points.map((p) => `<li>${p}</li>`).join('')}</ul></div></div>
  </article>`).join('');

// Each live popup starts when it scrolls near the screen, then opens its tab.
const starter = new IntersectionObserver((entries) => {
  for (const e of entries) {
    if (!e.isIntersecting) continue;
    starter.unobserve(e.target);
    const shot = e.target;
    const f = document.createElement('iframe');
    f.title = 'Heimdall demo';
    f.tabIndex = -1;
    f.src = `demo/?scenario=${shot.dataset.scenario}`;
    f.addEventListener('load', async () => {
      await openView(f, shot.dataset.view);
      setTimeout(() => shot.classList.add('ready'), 300);
    }, { once: true });
    shot.prepend(f);
  }
}, { rootMargin: '300px' });
document.querySelectorAll('.shot').forEach((s) => starter.observe(s));

// ---------------- Guide ----------------
const doc = $('doc');
const heads = [...doc.querySelectorAll('h3')];
$('toc').innerHTML = heads.map((h) => `<a href="#${h.id}">${h.textContent}</a>`).join('');
const links = [...$('toc').querySelectorAll('a')];
$('toc').addEventListener('click', (e) => {
  const a = e.target.closest('a');
  if (!a) return;
  e.preventDefault();
  doc.scrollTo({ top: $(a.hash.slice(1)).offsetTop - doc.offsetTop - 12 });
});
function spy() {
  const y = doc.scrollTop + 40;
  let at = 0;
  heads.forEach((h, i) => h.offsetTop - doc.offsetTop <= y && (at = i));
  links.forEach((a, i) => a.classList.toggle('on', i === at));
  $('npPos').textContent = `Ln ${Math.round(doc.scrollTop / 26) + 1}, Col 1`;
}
doc.addEventListener('scroll', spy, { passive: true });
spy();

$('ringStates').innerHTML = [
  [{ soc: 74 }, 'Charge level'],
  [{ soc: 52, state: 'charging' }, 'Charging'],
  [{ soc: 12, state: 'low' }, '15% or less'],
  [{ soc: 74, state: 'offline' }, 'Car asleep or no data'],
].map(([s, cap]) => `<figure>${ring(s)}${cap}</figure>`).join('');

'use strict';
/* Kestrel launcher page. The host (Program.cs) owns every value; this page
   shows them and sends what the player changes. */

const $ = (s, r = document) => r.querySelector(s);
const $$ = (s, r = document) => Array.from(r.querySelectorAll(s));
const IN_GAME = 'In-game (F10)';
const bridge = window.chrome && window.chrome.webview;

let S = null;                 // state from the host
let schema = {};              // key -> { k, l, h, kind, c: [[label, value]], def }
let page = 'play';
let query = '';
let advCat = 'display';
let setupStep = 0, setupOpen = false, setupCanClose = false;
let launchPhase = null;

function send(t, d) { const m = Object.assign({ t }, d || {}); if (bridge) bridge.postMessage(m); else if (window.mockHost) window.mockHost(m); }
function el(tag, attrs, ...kids) {
  const e = document.createElement(tag);
  if (attrs) for (const k in attrs) {
    const v = attrs[k];
    if (v == null || v === false) continue;
    if (k === 'class') e.className = v;
    else if (k.startsWith('on')) e.addEventListener(k.slice(2), v);
    else if (k === 'html') e.innerHTML = v;
    else e.setAttribute(k, v === true ? '' : v);
  }
  for (const k of kids.flat()) if (k != null && k !== false) e.append(k.nodeType ? k : document.createTextNode(k));
  return e;
}
const icon = (id, cls) => { const s = document.createElementNS('http://www.w3.org/2000/svg', 'svg'); if (cls) s.setAttribute('class', cls); s.innerHTML = '<use href="#' + id + '"/>'; return s; };
const val = k => S.values[k] != null ? S.values[k] : (schema[k] ? schema[k].def : '');
const set = (k, v) => { S.values[k] = v; send('set', { k, v }); };
const labelOf = (k, v) => { const o = schema[k]; if (!o || !o.c) return v; const c = o.c.find(c => c[1] === v); return c ? c[0] : v; };
const short = s => String(s).replace(/\s·\s\d+×\d+$/, '');

/* ------------------------------------------------------------ host messages */
if (bridge) bridge.addEventListener('message', e => receive(e.data));
function receive(m) {
  switch (m.t) {
    case 'storageInfo': storage = m.d; refreshStorage(); break;
    case 'storageProgress': $$('.storage-progress').forEach(node => { node.textContent = m.d; }); break;
    case 'storageBusy': storageBusy = m.d; refreshStorage(); break;
    case 'state': onState(m.d); break;
    case 'reportLog': showReportLog(m.d); break;
    case 'reportOpened': if ($('#reportNote')) closeDialog(); break;
    case 'toast': toast(m.d.text, m.d.kind); break;
    case 'launch': onLaunch(m.d); break;
    case 'progress': if (launchPhase === 'starting' || launchPhase === 'building') $('#launchText').textContent = m.d || $('#launchText').textContent; break;
    case 'update': { const c = $('#updateChip'); c.hidden = false; c.querySelector('span').textContent = 'Update ' + m.d.tag; break; }
    case 'updateChecked': $('#checkUpdate').classList.remove('busy'); $('#checkUpdate span').textContent = 'Check for updates'; break;
    case 'benchProgress': onBenchProgress(m.d); break;
    case 'benchDone': onBenchDone(m.d); break;
    case 'win': document.body.classList.toggle('max', !!m.d.max); $('#maxIcon').setAttribute('href', m.d.max ? '#i-restore' : '#i-max'); break;
  }
}

function onState(d) {
  const first = !S;
  S = d;
  schema = {};
  for (const o of d.schema) schema[o.k] = o;
  renderAll();
  if (first) {
    document.body.classList.add('ready');
    backdrop();
    if (S.firstRun) openSetup(false);
  }
}

function renderAll() {
  renderHeader();
  renderPlay();
  if (page === 'settings') renderSettings();
  renderMods();
  if (setupOpen) renderSetup();
}

/* ------------------------------------------------------------ frame: window, nav */
$('#bar').addEventListener('mousedown', e => {
  if (e.button !== 0 || e.target.closest('button')) return;
  send('win', { a: 'drag' });
});
$('#bar').addEventListener('dblclick', e => { if (!e.target.closest('button')) send('win', { a: 'max' }); });
$$('.win button').forEach(b => b.addEventListener('click', () => send('win', { a: b.dataset.win })));
$$('.edges i').forEach(i => i.addEventListener('mousedown', e => { if (e.button === 0) send('win', { a: 'resize', d: i.dataset.e }); }));
$$('#nav button').forEach(b => b.addEventListener('click', () => go(b.dataset.page)));
$('#updateChip').addEventListener('click', () => send('open', { what: 'release' }));
addEventListener('resize', () => { moveInk(); clearTimeout(window._rs); window._rs = setTimeout(backdrop, 150); closeMenu(); });

function go(p, after) {
  closeMenu(); closePresets();
  page = p;
  $$('#nav button').forEach(b => b.classList.toggle('on', b.dataset.page === p));
  $$('.page').forEach(s => s.classList.toggle('on', s.id === 'page-' + p));
  document.body.classList.toggle('inside', p !== 'play');
  if (p === 'settings') { renderSettings(); send('storageInfo'); }
  moveInk();
  if (after) requestAnimationFrame(after);
}
function moveInk() {
  const b = $('#nav button.on'), ink = $('#navInk');
  if (!b) return;
  ink.style.left = (b.offsetLeft + 12) + 'px';
  ink.style.width = (b.offsetWidth - 24) + 'px';
}

function renderHeader() {
  const on = S.mods.list.filter(m => m.on).length;
  $('#modCount').textContent = on && val('mods_enabled') !== '0' ? on : '';
  requestAnimationFrame(moveInk);
}

/* ------------------------------------------------------------ presets */
const IN_GAME_PRESET = 'Set settings ingame';
function selectedPreset() { return S.preset.highFps ? 'High FPS' : S.preset.recommended ? 'Recommended' : S.preset.inGame ? IN_GAME_PRESET : S.preset.console ? 'Console Default' : S.preset.activeCustom; }
function presetName() { return selectedPreset() || 'Custom'; }
function presetCards() {
  const presets = [
    { name: 'Recommended', action: 'presetRecommended', active: S.preset.recommended,
      hint: 'FSR Native and XeSS 2× with a variable 72 FPS target. High global illumination, volumetrics and volumetric lighting. Low lighting, reflections and shadows. Keeps your resolution.', detail: 'XeSS 2× · 72 FPS target' },
    { name: 'Console Default', action: 'presetConsole', active: S.preset.console,
      hint: 'Game graphics defaults for ' + val('console') + '. Keeps your output resolution.', detail: val('console') + ' · 120 Hz' },
    { name: 'High FPS', action: 'presetHighFps', active: S.preset.highFps,
      hint: 'FSR Quality, lighter world detail and XeSS 2× with a variable 72 FPS target. Applies Easy, Advanced and launcher preferences. Keeps your resolution.', detail: 'XeSS 2× · 72 FPS target' },
    { name: IN_GAME_PRESET, action: 'presetInGame', active: S.preset.inGame,
      hint: 'Adjust settings in F10 and F11. Global illumination starts at High.', detail: 'F10 Easy · F11 Advanced' }
  ];
  return el('div', { class: 'cards' }, presets.map(({name, action, active, hint, detail}, i) =>
    el('button', { class: 'pcard' + (active ? ' on' : ''), disabled: !action,
      title: hint || 'Settings pending',
      onclick: () => {
        if (S.running) return toast('Close the game first.', 'info');
        setupBase = null;
        closePresets();
        send(action);
      } },
      el('span', { class: 'n' }, String(i + 1).padStart(2, '0')),
      el('span', { class: 't' }, name),
      el('span', { class: 'd' }, detail || 'Settings pending'))));
}

let presetAnchor = null;
function openPresets(anchor) {
  const pop = $('#presetPop');
  if (!pop.hidden && presetAnchor === anchor) { closePresets(); return; }
  presetAnchor = anchor;
  pop.replaceChildren(el('h4', null, 'Presets'), presetCards());
  if (S.preset.custom.length) {
    pop.append(el('div', { class: 'customs' }, el('h4', null, 'Your presets'),
      S.preset.custom.map(n => el('button', { class: 'cpill' + (S.preset.activeCustom === n ? ' on' : ''),
        onclick: () => { if (S.running) return toast('Close the game first.', 'error'); send('presetLoad', { name: n }); closePresets(); } }, n))));
  }
  pop.hidden = false;
  $('#presetPick').classList.toggle('open', anchor === $('#presetPick'));
  if (anchor !== $('#presetPick')) {
    // Anchored to the settings chip: place it under the chip.
    document.body.append(pop);
    const r = anchor.getBoundingClientRect();
    Object.assign(pop.style, { position: 'fixed', left: Math.max(20, r.right - Math.min(760, innerWidth - 40)) + 'px', top: (r.bottom + 8) + 'px', bottom: 'auto' });
  } else {
    $('#page-play').append(pop);
    Object.assign(pop.style, { position: '', left: '', top: '', bottom: '' });
  }
}
function closePresets() { $('#presetPop').hidden = true; $('#presetPick').classList.remove('open'); presetAnchor = null; }
$('#presetPick').addEventListener('click', e => { e.stopPropagation(); openPresets($('#presetPick')); });
$('#presetChip').addEventListener('click', e => { e.stopPropagation(); openPresets($('#presetChip')); });
document.addEventListener('mousedown', e => {
  if (!$('#presetPop').hidden && !e.target.closest('#presetPop, #presetPick, #presetChip')) closePresets();
  if (!$('#menu').hidden && !e.target.closest('#menu, .select.open')) closeMenu();
});

/* ------------------------------------------------------------ play page */
function specs() {
  const v = val, out = [];
  const res = v('resolution');
  out.push({ k: 'resolution', label: res === 'Title Default' ? 'Game resolution' : res.replace('x', ' × ') });
  const up = v('upscaler');
  {
    let u = short(labelOf('upscaler', up)).replace(' (XeSS input)', '').replace('AMD ', '').replace(' (NVIDIA)', '');
    const q = v('upscaler_mode');
    if (q !== IN_GAME) u += ' · ' + short(labelOf('upscaler_mode', q));
    out.push({ k: 'upscaler', label: u });
  }
  const fg = v('frame_generation');
  const fgOff = fg === 'off';
  out.push({ k: 'frame_generation', label: fgOff ? 'No frame gen' : fg === IN_GAME ? 'Frame gen · Default' : 'Frame gen ' + fg.replace('x', '×'), on: !fgOff && fg !== IN_GAME });
  out.push({ k: 'rt_local_shadows', label: v('light_rt') === '1' ? 'Ray tracing · light' : 'RT shadows', on: v('light_rt') === '1' });
  if (v('hdr') === '1') out.push({ k: 'hdr', label: 'HDR', on: true });
  const mods = S.mods.list.filter(m => m.on).length;
  if (mods && v('mods_enabled') !== '0') out.push({ page: 'mods', label: mods + (mods === 1 ? ' mod' : ' mods'), on: true });
  return out;
}

function renderPlay() {
  const g = S.game;
  $('#heroEyebrow').innerHTML = '';
  $('#heroEyebrow').append(val('console') === 'Xbox Series S' ? 'Series S profile' : 'Series X profile', el('b', null, '  /  '), 'Translation runtime');
  const sub = $('#heroSub');
  sub.replaceChildren(el('span', { class: 'ver' }, 'Kestrel × Ryuki · ' + S.version));
  if (S.gpu) sub.append(el('span', null, S.gpu.replace(/\(R\)|\(TM\)/g, '').replace('AMD Radeon', 'Radeon')));
  if (S.screen) sub.append(el('i', { class: 'dot' }), el('span', null, S.screen.replace('x', ' × ') + ' screen'));

  let alert = null;
  if (!g.runtime) alert = ['KXR runtime missing (bin\\kxr37-n7.exe).', null];
  else if (!g.exe) alert = [g.dir ? 'The game was not found in that folder.' : 'Choose your game folder.', ['Find the game', () => openSetup(true)]];
  else if (!g.appdata || !g.ttdb || !g.shaders || !g.manifest) alert = ['The game folder is missing ' + [!g.manifest && 'MicrosoftGame.config', !g.shaders && 'shaders.rpf', !g.appdata && 'appdata0.rpf', !g.ttdb && 'ttdb_graphics.ttpf'].filter(Boolean).join(' and ') + '.', ['Check', () => openSetup(true)]];
  $('#alert').hidden = !alert;
  if (alert) {
    $('#alertText').textContent = alert[0];
    const a = $('#alertAction');
    a.hidden = !alert[1];
    if (alert[1]) { a.textContent = alert[1][0]; a.onclick = alert[1][1]; }
  }

  $('#presetName').textContent = presetName();
  $('#specs').replaceChildren(...specs().map(s => el('button', {
    class: 'spec', title: s.page ? 'Open Mods' : 'Change in Settings',
    onclick: () => s.page ? go(s.page) : jumpTo(s.k)
  }, s.on != null ? el('i', { class: s.on ? 'on' : '' }) : null, el('b', null, s.label))));

  const btn = $('#play');
  btn.classList.toggle('busy', !!(S.running || S.building));
  btn.classList.toggle('blocked', !g.ok);
  btn.querySelector('.txt').textContent = S.building ? 'Building' : S.running ? 'Running' : 'Play';
  const after = val('after_launch');
  $('#playNote').textContent = S.running ? 'KXR is running' : after === 'close' ? 'The launcher closes when the game starts' : after === 'minimize' ? 'The launcher minimizes while you play' : '';
}

$('#play').addEventListener('click', () => {
  if (!S || S.running) return;
  if (!S.game.ok) { openSetup(true); return; }
  showLaunch('starting', 'Starting KXR', 'Preparing the game…');
  send('play');
});

/* ------------------------------------------------------------ launch overlay */
function showLaunch(phase, title, text, log) {
  launchPhase = phase;
  $('#launch').hidden = false;
  $('#launchTitle').textContent = title;
  $('#launchText').textContent = text || '';
  const bar = $('#launchBar');
  bar.className = 'launch-bar' + (phase === 'failed' ? ' fail' : phase === 'running' || phase === 'built' ? ' done' : '');
  bar.firstChild.style.width = '';
  $('#launchLog').hidden = !log;
  $('#launchLog').textContent = log || '';
  $('#launchActions').hidden = !(phase === 'failed' || phase === 'built' || phase === 'benched');
  $('#launchLogBtn').hidden = phase !== 'failed' && phase !== 'benched';
  $('#launchLogBtn').lastChild.textContent = phase === 'benched' ? 'Open results' : benchLog ? 'Open bench.log' : 'Open play.log';
  $('#launchCopy').hidden = !log;
  $('#launchStop').hidden = phase !== 'building' && phase !== 'benching';
  $('#launchStop').textContent = phase === 'benching' ? 'Stop the benchmark' : 'Stop building';
  $('#benchZones').hidden = phase !== 'benching';
  $('#benchResult').hidden = phase !== 'benched';
  $('.launch-mark').hidden = phase === 'benched';
}
function hideLaunch() { $('#launch').hidden = true; launchPhase = null; benchLog = false; }
let benchLog = false;
function onBenchProgress(d) {
  if (launchPhase !== 'benching') showLaunch('benching', 'Benchmark', '');
  $('#launchText').textContent = d.text;
  const bar = $('#launchBar');
  bar.classList.toggle('meter', !!d.world);
  bar.firstChild.style.width = d.world ? Math.round(d.done * 100) + '%' : '';
  const names = ['Island road', 'House', 'City loop'];
  $('#benchZones').replaceChildren(...names.map((n, i) => {
    const z = d.zones[i];
    return el('div', { class: z ? '' : 'wait' }, el('span', null, n), z ? [el('b', null, z.avg), el('small', null, 'fps · 1% low ' + z.low)] : el('b', null, '–'));
  }));
}
function onBenchDone(d) {
  showLaunch('benched', 'Benchmark done', '');
  $('#launchBar').className = 'launch-bar fail';
  $('#benchResult').replaceChildren(
    el('div', { class: 'bench-big' },
      el('div', null, el('b', null, d.avg), el('span', null, 'Average fps')),
      el('div', null, el('b', null, d.low), el('span', null, '1% low fps')),
      el('div', null, el('b', null, d.p99), el('span', null, '99th pct ms'))),
    el('table', { class: 'bench-table' },
      el('tr', null, el('th', null, 'Zone'), el('th', null, 'Average'), el('th', null, '1% low'), el('th', null, 'Worst frame')),
      d.zones.map(z => el('tr', null, el('td', null, z.name), el('td', null, z.avg + ' fps'), el('td', null, z.low + ' fps'), el('td', null, z.worst + ' ms')))),
    el('div', { class: 'bench-setup' }, d.setup + (d.file ? '  ·  results\\' + d.file : '')));
}
function onLaunch(d) {
  switch (d.phase) {
    case 'starting': showLaunch('starting', 'Starting KXR', 'Preparing the game…'); break;
    case 'building': showLaunch('building', 'Building shader cache', 'This can take several minutes. It stops by itself when done.'); break;
    case 'running': {
      const after = val('after_launch');
      showLaunch('running', 'KXR is running', after === 'close' ? 'See you out there.' : '');
      if (after !== 'close') setTimeout(hideLaunch, 1400);
      break;
    }
    case 'built': showLaunch('built', 'Shader cache ready', d.text); break;
    case 'benching': benchLog = true; showLaunch('benching', 'Benchmark', 'Starting the game…'); onBenchProgress({ world: false, done: 0, text: 'Starting the game…', zones: [] }); break;
    case 'failed': showLaunch('failed', launchPhase === 'benching' || benchLog ? 'Benchmark stopped' : "The game didn't start", d.text, d.log); break;
    case 'exited': hideLaunch(); toast('Game closed.', 'info'); break;
  }
}
$('#launchClose').addEventListener('click', hideLaunch);
$('#launchLogBtn').addEventListener('click', () => send('open', { what: launchPhase === 'benched' ? 'results' : benchLog ? 'benchlog' : 'log' }));
$('#launchCopy').addEventListener('click', () => { navigator.clipboard.writeText($('#launchLog').textContent).then(() => toast('Log copied.', 'ok')); });
$('#launchStop').addEventListener('click', () => send('stop'));

/* ------------------------------------------------------------ settings model */
const inEasyMenu = k => S.easy.some(g => g.keys.includes(k));
const menuKey = k => inEasyMenu(k) ? 'F10' : 'F11';
const handlesMenu = k => S.menuKeys.includes(k);
const usesF10 = k => val('ui_f10_' + k) === '1';
const chooseF10 = k => send('set', { k, v: '@f10' });
let storage = {}, storageBusy = false, moveCache = true;
function refreshStorage() {
  $$('.storage-panel').forEach(panel => {
    const setup = panel.dataset.setup === 'yes';
    panel.replaceWith(storagePanel(setup));
  });
  if (setupOpen && setupStep === 0) $('#setupNext').disabled = storageBusy || !S.game.ok;
}
function storagePanel(setup) {
  const d = storage, locked = storageBusy || S.running || S.building;
  const panel = el('div', { class: 'storage-panel', 'data-setup': setup ? 'yes' : 'no' });
  const button = (text, action, disabled = false) => el('button', { class: 'btn', disabled: locked || disabled,
    onclick: () => send('storageAction', { action, move: moveCache ? '1' : '0' }) }, text);
  const title = el('h3', null, setup ? 'Shader & cache location' : 'KXR cache');
  const box = el('div', { class: 'card storage-box' },
    el('div', { class: 'storage-location' }, el('span', { title: d.path || '' }, d.path || (d.error ? 'Unavailable' : 'Checking location…')),
      el('div', { class: 'storage-buttons' }, button('Browse…', 'browse'), d.custom && button('Reset location', 'reset'))),
    el('div', { class: 'storage-size' }, [d.usage && d.usage + ' used', d.free].filter(Boolean).join(' · ')),
    d.error && el('p', { class: 'storage-error' }, d.error + ' Uncheck Move existing cache to switch without it.'),
    el('label', { class: 'report-choice' }, el('input', { type: 'checkbox', checked: moveCache, disabled: locked,
      onchange: e => { moveCache = e.target.checked; refreshStorage(); } }), 'Move existing cache'),
    !setup && el('p', null, 'Includes shaders, pipelines, streamed data and images. Saves and launcher data stay in place.'),
    !setup && el('div', { class: 'storage-buttons' }, button('Clear KXR cache…', 'clear', !!d.error || !d.usage),
      el('button', { class: 'btn', disabled: storageBusy, onclick: () => send('storageInfo') }, 'Refresh')));
  panel.append(title, box);
  if (!setup && (d.amdPath || d.amdError)) {
    panel.append(el('h3', null, 'AMD driver cache · Experimental'),
      el('div', { class: 'card storage-box' },
        el('div', { class: 'storage-location' }, d.amdPath || 'Unavailable'),
        el('div', { class: 'storage-size' }, [d.amdUsage && d.amdUsage + ' used', d.amdFree].filter(Boolean).join(' · ')),
        el('p', null, 'Shared by all DirectX games on this Windows account. Close GPU apps first. Keep the NTFS drive connected and restore the cache before uninstalling KXR.'),
        d.amdError ? el('p', { class: 'storage-error' }, d.amdError) :
        el('div', { class: 'storage-buttons' }, d.amdMoved ? button('Restore AMD location…', 'restore') : button('Move AMD cache…', 'amd'))));
  }
  if (locked) panel.prepend(el('p', { class: 'storage-progress' }, storageBusy ? 'Updating cache files… Keep KXR open.' : 'Close the game before changing storage.'));
  return panel;
}


function categories() {
  const list = [...S.advanced];
  list.splice(list.findIndex(c => c.id === 'shaders') + 1, 0, { id: 'storage', t: 'Storage', keys: [] });
  return list;
}
const changed = k => { const o = schema[k]; return o && o.kind !== 'folder' && o.k !== 'game_dir' && String(val(k)) !== String(o.def); };

/* ------------------------------------------------------------ settings page */
$$('#modeSeg button').forEach(b => b.addEventListener('click', () => { set('ui_mode', b.dataset.mode); renderSettings(); }));
$('#search').addEventListener('input', e => { query = e.target.value.trim().toLowerCase(); renderSettings(); });
$('#search').addEventListener('keydown', e => { if (e.key === 'Escape') { e.target.value = ''; query = ''; renderSettings(); e.target.blur(); } });

const compactSettings = matchMedia('(max-width: 1090px)');
compactSettings.addEventListener('change', () => {
  if (document.body.classList.contains('easy')) renderSettings();
});

function easyGrid() {
  const sections = S.easy.map(g => group(g.t, g.keys, true)).filter(Boolean);
  sections.push(el('div', { class: 'group' }, el('h3', null, 'More'), el('div', { class: 'card' }, tools())));
  const grid = el('div', { class: 'easy-grid' });
  if (compactSettings.matches) {
    grid.append(...sections);
  } else {
    grid.classList.add('two-columns');
    // Keep each pair on its usual side, but let each column flow independently.
    const columns = [el('div', { class: 'easy-column' }), el('div', { class: 'easy-column' })];
    sections.forEach((section, i) => columns[i % 2].append(section));
    grid.append(...columns);
  }
  return grid;
}

function renderSettings() {
  if (!S) return;
  const mode = query ? 'advanced' : (val('ui_mode') || 'easy');
  document.body.classList.toggle('easy', mode === 'easy');
  $$('#modeSeg button').forEach(b => b.classList.toggle('on', b.dataset.mode === mode));
  $('#presetChip').replaceChildren('Preset ', el('b', null, presetName()), icon('i-chev'));
  const list = $('#list');
  const keep = list.scrollTop, focusKey = document.activeElement && document.activeElement.dataset ? document.activeElement.dataset.k : null;
  const cats = categories();
  if (mode === 'easy') {
    list.replaceChildren(easyGrid());
  } else if (query) {
    const storageMatch = /storage|cache|shader folder|disk space/.test(query);
    const hits = cats.filter(c => c.keys).map(c => ({ c, keys: c.keys.filter(k => match(k)) })).filter(x => x.keys.length);
    list.replaceChildren(...(storageMatch ? [storagePanel(false)] : []), ...(hits.length || storageMatch ? hits.map(x => group(x.c.t, x.keys, false)) : [el('div', { class: 'empty' }, 'Nothing matches “' + query + '”.')]));
  } else {
    const c = cats.find(c => c.id === advCat) || cats[1];
    const parts = [];
    if (c.groups) parts.push(...c.groups);
    else parts.push({ t: c.t, keys: c.keys });
    list.replaceChildren(...parts.map(p => group(p.t, p.keys, false, c.id === 'engine' ? 'Saved to the game’s settings.ini' : null)));
    if (c.id === 'storage') list.replaceChildren(storagePanel(false));
    if (c.tools) list.append(el('div', { class: 'group' }, el('h3', null, 'Tools'), el('div', { class: 'card' }, tools())));
    if (c.cache) list.append(el('div', { class: 'group' }, el('h3', null, 'Shader cache'), el('div', { class: 'card' },
      el('div', { class: 'tools' }, el('button', { class: 'btn', onclick: buildCache }, 'Build shader cache now'),
        el('span', { class: 'muted', style: 'align-self:center;font-size:12.5px' }, 'Runs the game headless to prepare every pipeline, then stops.')))));
  }
  // Category list
  const cl = $('#cats');
  cl.replaceChildren(...cats.map(c => {
    if (c.sep) return el('hr');
    if (c.id === 'storage') return el('button', { class: advCat === 'storage' && !query ? 'on' : '', onclick: () => {
      advCat = 'storage'; query = ''; $('#search').value = ''; renderSettings(); $('#list').scrollTop = 0; send('storageInfo');
    } }, 'Storage');
    const n = c.keys.filter(changed).length;
    return el('button', { class: c.id === advCat && !query ? 'on' : '', onclick: () => { advCat = c.id; query = ''; $('#search').value = ''; renderSettings(); $('#list').scrollTop = 0; } },
      c.t, el('span', { class: 'n' + (n ? ' edited' : '') }, n ? n + ' changed' : String(c.keys.length)));
  }));
  list.scrollTop = keep;
  if (focusKey) { const f = list.querySelector('[data-k="' + focusKey + '"]'); if (f && f.matches('input')) f.focus(); }
  renderPresetsCard(mode);
  if (S.bench?.available) renderBenchCard(); else $('#benchCard').hidden = true;
}

function match(k) {
  const o = schema[k];
  return o && (o.l.toLowerCase().includes(query) || o.k.includes(query) || o.h.toLowerCase().includes(query) || (S.easyLabels[k] || '').toLowerCase().includes(query));
}

function group(title, keys, easy, note) {
  const rows = keys.map(k => row(k, easy)).filter(Boolean);
  if (!rows.length) return null;
  return el('div', { class: 'group' }, el('h3', null, title, note ? el('small', null, note) : null), el('div', { class: 'card' }, rows));
}

function graphicsNote(k) {
  if (k === 'frame_generator' && val(k) === 'xess') {
    return el('small', { class: 'fsr-note' }, 'Restart to switch to or from XeSS FG. XeSS controls frame pacing and supports up to 2× here.');
  }
  if (k === 'mvfg_target' && val('frame_generator') === 'xess') {
    return el('small', { class: 'fsr-note' }, 'Experimental. KXR skips some generated frames to approach the target. 72 FPS needs at least 36 real FPS. Off restores fixed 2×.');
  }
  if (k === 'mvfg_target' && val('upscaler') === 'optiscaler') {
    return el('small', { class: 'fsr-note' }, 'OptiScaler handles upscaling. FSR handles frame generation when enabled. Restart to apply target changes.');
  }
  if (k === 'mvfg_target' && val('frame_generator') === 'fsr') {
    return el('small', { class: 'fsr-note' }, 'FSR adds up to one frame per real frame. A 72 FPS target needs at least 36 real FPS.');
  }
  if (k !== 'upscaler') return null;
  const text = {
    fsr41: 'Newer FSR 4 neural model. RX 6000 (RDNA 2) and RX 7000 (RDNA 3) use INT8. RX 9000 (RDNA 4) uses FP8. Selected RDNA 3.5 chips and Z2 A also support INT8. Falls back to Auto if unavailable.',
    fsr31: 'Conventional upscaling without a neural model. Falls back to Auto if unavailable.'
  }[val(k)];
  return text ? el('small', { class: 'fsr-note' }, text) : null;
}

function row(k, easy) {
  const o = schema[k];
  if (!o) return null;
  const r = el('div', { class: 'row' + (!easy && changed(k) ? ' changed' : ''), id: 'row-' + k });
  const first = o.h.split(/(?<=\.)\s/)[0];
  r.append(el('div', { class: 'lab' }, el('b', null, easy && S.easyLabels[k] || o.l), !easy || k === 'game_dir' ? el('small', null, k === 'game_dir' ? (S.game.ok ? 'Found ' + 'game_scarlett_master.exe' : 'Not found') : first) : null));
  if (!easy && changed(k)) r.append(el('button', { class: 'icon-btn reset', title: 'Back to default (' + labelOf(k, o.def) + ')', onclick: () => set(k, o.def) }, icon('i-reset')));
  r.append(control(o));
  const note = graphicsNote(k);
  if (note) {
    r.classList.add('with-note');
    r.append(note);
  }
  if (k === 'mvfg_target' || k === 'mvfg_strength') {
    r.title = o.h;
    const c = r.querySelector('button.select, button.switch');
    if (c) c.title = o.h;
  }
  const show = () => showHelp(k);
  r.addEventListener('mouseenter', show);
  r.addEventListener('focusin', show);
  return r;
}

function control(o, setup = false) {
  const k = o.k, v = val(k);
  const allowF10 = handlesMenu(k) && (!setup || usesF10(k));
  const managed = allowF10 && usesF10(k);
  if (o.kind === 'toggle') {
    const b = el('button', { class: 'switch' + (v === '1' ? ' on' : ''), role: 'switch', 'aria-checked': v === '1', 'aria-label': o.l }, el('i'));
    b.addEventListener('click', () => { const nv = val(k) === '1' ? '0' : '1'; b.classList.toggle('on', nv === '1'); set(k, nv); });
    if (!allowF10) return b;
    return el('div', { class: 'f10-toggle' },
      el('button', { class: 'f10-link' + (managed ? ' on' : ''), 'aria-pressed': String(managed),
        title: 'Keep this value until you change it in ' + menuKey(k) + '. Use the switch to change it here.',
        onclick: () => managed ? set(k, v) : chooseF10(k) }, 'Set in game'), b);
  }
  if (o.kind === 'choice') {
    const labels = o.c.map(c => short(c[0]));
    if (!allowF10 && o.c.length <= 4 && labels.join('').length <= 30 && Math.max(...labels.map(l => l.length)) <= 12) {
      return el('div', { class: 'seg' }, o.c.map(c => el('button', { class: c[1] === v ? 'on' : '', onclick: () => set(k, c[1]) }, short(c[0]))));
    }
    const showMenuOption = allowF10 && k !== 'gi_quality';
    const current = managed && showMenuOption ? '@f10' : v;
    const label = labelOf(k, v);
    const choices = showMenuOption ? [['Set in game', '@f10'], ...o.c] : o.c;
    const b = el('button', { class: 'select', title: managed ? menuKey(k) + ' starts at ' + label + '. Changes carry over to the next launch.' : label },
      el('span', null, managed ? 'Set in game · ' + short(label) : label), icon('i-chev'));
    b.addEventListener('click', () => openMenu(b, choices, current, nv => nv === '@f10' ? chooseF10(k) : set(k, nv)));
    return b;
  }
  if (o.kind === 'folder') {
    const isGame = k === 'game_dir';
    return el('div', { class: 'path' },
      el('span', { class: 'val' + (v ? '' : ' empty'), title: v }, v || (isGame ? 'Not set' : 'Default (bin)')),
      !isGame && v ? el('button', { class: 'icon-btn', title: 'Use the default', onclick: () => set(k, '') }, icon('i-x')) : null,
      el('button', { class: 'btn', onclick: () => send(isGame ? 'pickGame' : 'pickFolder', { k }) }, isGame ? 'Change' : 'Browse'));
  }
  const input = el('input', { class: 'field', value: v, 'data-k': k, spellcheck: 'false', placeholder: o.def || '' });
  const commit = () => { if (input.value !== val(k)) set(k, input.value); };
  input.addEventListener('change', commit);
  input.addEventListener('keydown', e => { if (e.key === 'Enter') input.blur(); if (e.key === 'Escape') { input.value = val(k); input.blur(); } });
  if (k === 'overrides') input.style.minWidth = '300px';
  return input;
}

function showHelp(k) {
  const o = schema[k];
  if (!o) return;
  $('#helpKey').textContent = k;
  $('#helpTitle').textContent = o.l;
  $('#helpText').textContent = (o.h || '') + (handlesMenu(k) && k !== 'gi_quality'
    ? ' Choose Set in game to keep this value and adjust it with ' + menuKey(k) + '. Confirmed edits carry over to the next launch.' : '');
  $('#helpDef').replaceChildren(...(o.kind === 'choice' || o.kind === 'toggle' ? ['Default ', el('b', null, short(labelOf(k, o.def)))] : []));
}
function resetHelp() {
  $('#helpKey').textContent = '';
  $('#helpTitle').textContent = 'Settings';
  $('#helpText').textContent = 'Point at a setting to see what it does.\nChanges save as you make them and apply the next time you play.';
  $('#helpDef').replaceChildren();
}

function tools() {
  return el('div', { class: 'tools' },
    el('button', { class: 'btn', onclick: () => openSetup(true) }, 'Run setup again'),
    el('button', { class: 'btn', onclick: () => send('importSaves') }, 'Import saves'),
    el('button', { class: 'btn', onclick: () => send('open', { what: 'data' }) }, icon('i-folder'), 'Saves & game settings'),
    el('button', { class: 'btn', onclick: () => send('open', { what: 'logs' }) }, icon('i-log'), 'Logs'),
    el('button', { class: 'btn', onclick: () => send('open', { what: 'art' }) }, icon('i-folder'), 'Backdrop pictures'));
}

function buildCache() {
  if (S.running) return toast('Close the game first.', 'error');
  showLaunch('building', 'Building shader cache', 'Starting…');
  send('buildCache');
}

function renderPresetsCard(mode) {
  const card = $('#presetsCard');
  const name = el('input', { class: 'field', placeholder: 'Name this setup', maxlength: '40', spellcheck: 'false' });
  const rename = n => {
    const input = el('input', { class: 'field', value: n, maxlength: '40', 'aria-label': 'New preset name' });
    openDialog('Rename preset', input, 'Rename', () => send('presetRename', { name: n, next: input.value.trim() }));
    input.addEventListener('keydown', e => { if (e.key === 'Enter') $('#dlgOk').click(); });
    input.select();
  };
  const save = () => {
    const n = name.value.trim();
    if (!n) return name.focus();
    if (S.running) return toast('Close the game first.', 'info');
    const write = () => send('presetSave', { name: n });
    if (S.preset.custom.some(p => p.toLowerCase() === n.toLowerCase()))
      openDialog('Replace preset?', el('p', null, 'Replace “' + n + '” with your current settings?'), 'Replace', write);
    else write();
  };
  name.addEventListener('keydown', e => { if (e.key === 'Enter') save(); });
  card.replaceChildren(el('h4', null, 'Your presets'),
    S.preset.custom.length ? el('div', { class: 'plist' }, S.preset.custom.map(n =>
      el('div', { class: 'p' + (S.preset.activeCustom === n ? ' on' : '') }, el('span', { title: n }, n),
        el('button', { class: 'btn ghost rename', style: 'height:26px;padding:0 6px;font-size:12px', onclick: () => rename(n) }, 'Rename'),
        el('button', { class: 'btn ghost', style: 'height:26px;padding:0 10px;font-size:12px', onclick: () => { if (S.running) return toast('Close the game first.', 'error'); send('presetLoad', { name: n }); } }, 'Load'),
        el('button', { class: 'icon-btn', title: 'Delete (to the Recycle Bin)', onclick: () => openDialog('Delete preset?', el('p', null, 'Move “' + n + '” to the Recycle Bin? Your current settings will stay the same.'), 'Delete', () => send('presetDelete', { name: n })) }, icon('i-trash')))))
      : el('p', { class: 'muted', style: 'font-size:12.5px' }, 'Save everything as it is now, launcher and game settings together.'),
    el('div', { class: 'save' }, name, el('button', { class: 'btn', onclick: save }, 'Save')));
}

function jumpTo(k) {
  const cat = categories().find(c => c.keys && c.keys.includes(k));
  const inEasy = inEasyMenu(k);
  query = ''; $('#search').value = '';
  if (!inEasy && cat) { set('ui_mode', 'advanced'); advCat = cat.id; } else if (cat && val('ui_mode') === 'advanced') advCat = cat.id;
  go('settings', () => {
    const r = document.getElementById('row-' + k);
    if (!r) return;
    r.scrollIntoView({ block: 'center' });
    r.classList.add('flash');
    showHelp(k);
  });
}

/* ------------------------------------------------------------ dropdown menu */
let menuDone = null;
function openMenu(anchor, choices, current, onPick) {
  const m = $('#menu');
  if (!m.hidden && anchor.classList.contains('open')) { closeMenu(); return; }
  closeMenu();
  anchor.classList.add('open');
  menuDone = () => anchor.classList.remove('open');
  m.replaceChildren(...choices.map(c => el('button', { class: c[1] === current ? 'on' : '',
    title: c[1] === 'fsr41' || c[1] === 'fsr31' ? schema.upscaler.h : null,
    onclick: () => { closeMenu(); onPick(c[1]); } }, icon('i-check'), c[0])));
  m.hidden = false;
  const r = anchor.getBoundingClientRect();
  m.style.minWidth = r.width + 'px';
  const h = Math.min(360, m.scrollHeight + 2);
  const below = innerHeight - r.bottom - 12;
  m.style.left = Math.min(r.left, innerWidth - m.offsetWidth - 12) + 'px';
  m.style.top = (below >= h || below > r.top ? r.bottom + 6 : r.top - h - 6) + 'px';
  const on = m.querySelector('.on');
  if (on) { on.classList.add('hi'); on.scrollIntoView({ block: 'nearest' }); }
}
function closeMenu() { const m = $('#menu'); m.hidden = true; if (menuDone) { menuDone(); menuDone = null; } }
$('#menu').addEventListener('mousemove', e => { const b = e.target.closest('button'); if (b) { $$('#menu .hi').forEach(x => x.classList.remove('hi')); b.classList.add('hi'); } });

addEventListener('keydown', e => {
  const m = $('#menu');
  if (!m.hidden) {
    const items = $$('#menu button'), i = items.findIndex(b => b.classList.contains('hi'));
    if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
      e.preventDefault();
      const n = items[Math.max(0, Math.min(items.length - 1, i + (e.key === 'ArrowDown' ? 1 : -1)))];
      items.forEach(b => b.classList.remove('hi')); n.classList.add('hi'); n.scrollIntoView({ block: 'nearest' });
    } else if (e.key === 'Enter' && i >= 0) { e.preventDefault(); items[i].click(); }
    else if (e.key === 'Escape') closeMenu();
    return;
  }
  if (e.key === 'Escape') {
    if (!$('#presetPop').hidden) closePresets();
    else if (setupOpen && setupCanClose) closeSetup();
    else if (!$('#dlg').hidden) closeDialog();
    else if (launchPhase === 'failed' || launchPhase === 'built' || launchPhase === 'benched') hideLaunch();
  }
  if ((e.ctrlKey && e.key.toLowerCase() === 'f')) { e.preventDefault(); go('settings', () => $('#search').focus()); }
});

/* ------------------------------------------------------------ benchmark (Settings page) */
function renderBenchCard() {
  const card = $('#benchCard'), b = S.bench || {};
  const hist = b.history || [];
  const last = hist[0];
  card.replaceChildren(...[
    el('div', { class: 'bh' }, icon('i-gauge'), el('b', null, 'Benchmark')),
    el('div', { class: 'seg bench-mode' },
      el('button', { class: benchStandard ? null : 'on', onclick: () => { benchStandard = false; renderBenchCard(); } }, 'My settings'),
      el('button', { class: benchStandard ? 'on' : null, onclick: () => { benchStandard = true; renderBenchCard(); } }, 'Standard')),
    el('p', null, benchStandard
      ? "The Universal Benchmark's standard settings: 2560×1440, upscaler on Quality, no frame generation, uncapped. Scores compare with any PC's standard run."
      : 'The game flies a fixed route on your current settings, about 7 minutes once in the world, and measures every frame.'),
    el('button', { class: 'btn primary', disabled: !b.available || S.running || null, onclick: askBench }, b.running ? 'Running…' : 'Run benchmark'),
    last ? el('div', { class: 'last' }, el('span', { class: 'fps' }, last.avg, el('small', null, 'FPS')), el('span', null, '1% low ' + last.low + ' · ' + last.date.slice(5)) ) : null,
    hist.length > 1 ? el('div', { class: 'hist' }, hist.slice(1).map(h => el('div', { title: h.settings }, el('span', null, h.date.slice(5) + '  ' + h.settings), el('b', null, h.avg)))) : null,
    hist.length ? el('div', { class: 'links' }, el('button', { class: 'link', onclick: () => send('open', { what: 'results' }) }, 'All results')) : null,
    !b.available ? el('p', { style: 'margin:10px 0 0;color:var(--warn)' }, 'The benchmark files are missing (bench\\kit).') : null].filter(Boolean));
}
var benchStandard = localStorage.getItem('benchStandard') === '1';
function askBench() {
  if (S.running) return toast('Close the game first.', 'error');
  localStorage.setItem('benchStandard', benchStandard ? '1' : '0');
  const what = benchStandard
    ? "the Universal Benchmark's standard settings (2560×1440, upscaler on Quality, no frame generation, uncapped; your own settings are not used or changed)"
    : 'your current settings (' + presetName() + ')';
  openDialog('Run the benchmark?', [
    el('p', null, 'KXR starts the game with ' + what + ', loads your latest save and flies the camera along three zones: the island road, a house and a city loop.'),
    el('ul', null,
      el('li', null, 'About 7 minutes once in the world. A first run also builds shaders.'),
      el('li', null, "Don't touch the mouse, keyboard or pad until it ends."),
      el('li', null, 'It plays on a copy of your saves, with mods off. The game closes by itself.')),
  ], 'Start', () => { benchLog = true; send('bench', { standard: benchStandard }); });
}

/* ------------------------------------------------------------ dialog */
let dlgOk = null;
function openDialog(title, body, okText, onOk) {
  $('#dlgTitle').textContent = title;
  $('#dlgBody').replaceChildren(...[].concat(body).filter(Boolean));
  $('#dlgOk').textContent = okText;
  dlgOk = onOk;
  $('#dlg').hidden = false;
  const t = $('#dlgBody textarea, #dlgBody input');
  setTimeout(() => (t || $('#dlgOk')).focus(), 50);
}
function closeDialog() { $('#dlg').hidden = true; dlgOk = null; }
$('#dlgCancel').addEventListener('click', closeDialog);
$('#dlgOk').addEventListener('click', () => { const f = dlgOk; if (!$('#reportNote')) closeDialog(); if (f) f(); });
$('#dlg').addEventListener('mousedown', e => { if (e.target.id === 'dlg') closeDialog(); });

/* ------------------------------------------------------------ updates and reports (Play page) */
$('#checkUpdate').addEventListener('click', () => {
  const b = $('#checkUpdate');
  b.classList.add('busy');
  b.querySelector('span').textContent = 'Checking…';
  send('checkUpdate');
});
$('#reportBtn').addEventListener('click', () => {
  const text = el('textarea', { id: 'reportNote', maxlength: 500, placeholder: 'What happened? What were you doing just before it happened?', spellcheck: 'true' });
  const toggle = el('input', { id: 'includeLog', type: 'checkbox' });
  const preview = el('textarea', { id: 'reportExcerpt', maxlength: 420, spellcheck: 'false', 'aria-label': 'Review and edit the log excerpt' });
  const extra = el('div', { id: 'reportExtra', hidden: true },
    el('p', { id: 'logStatus' }),
    preview,
    el('button', { id: 'saveReportLog', class: 'link', onclick: () => send('saveReportLog') }, 'Save a longer log to attach…'));
  toggle.addEventListener('change', () => {
    extra.hidden = !toggle.checked;
    if (!toggle.checked) return;
    if (preview.dataset.ready) return;
    preview.hidden = $('#saveReportLog').hidden = true;
    $('#logStatus').textContent = 'Reading play.log…';
    send('previewReportLog');
  });
  openDialog('Report a problem', [
    el('p', null, 'Opening a draft sends your description, KXR and Windows versions, GPU, display and settings to GitHub in the link. Posted issues are public.'),
    text,
    el('label', { class: 'report-choice' }, toggle, 'Include play log excerpt'),
    extra
  ], 'Open GitHub draft', () => send('report', { text: text.value, log: toggle.checked && !preview.hidden ? preview.value : '' }));
});
function showReportLog(log) {
  const preview = $('#reportExcerpt');
  if (!preview || $('#dlg').hidden) return;
  preview.value = log || '';
  if (log) preview.dataset.ready = '1';
  preview.hidden = $('#saveReportLog').hidden = !log;
  $('#logStatus').textContent = log
    ? 'Check for personal details. Only the lines below go in the link. The optional file contains up to 400 redacted lines before your edits. Review it before attaching.'
    : 'No readable play.log yet. You can still send a report.';
}
/* ------------------------------------------------------------ mods */
$('#modsAdd').addEventListener('click', () => send('modsAdd'));
$('#modsFolder').addEventListener('click', () => send('open', { what: 'mods' }));
$('#modsMaster').addEventListener('click', () => set('mods_enabled', val('mods_enabled') === '0' ? '1' : '0'));

function renderMods() {
  const on = val('mods_enabled') !== '0';
  $('#modsMaster').classList.toggle('on', on);
  const list = $('#modsList');
  const mods = S.mods.list;
  if (!mods.length) {
    list.replaceChildren(el('div', { class: 'dropzone' }, el('div', null,
      icon('i-drop'), el('b', null, 'Drop mods here'),
      el('p', null, 'Drag .asi, .dll or .zip files anywhere onto this window, or pick them. KXR loads them by itself: no ASI loader needed.'),
      el('button', { class: 'btn primary', onclick: () => send('modsAdd') }, icon('i-plus'), 'Add mods'))));
  } else {
    list.replaceChildren(...mods.map((m, i) => {
      const sw = el('button', { class: 'switch' + (m.on ? ' on' : ''), role: 'switch', 'aria-label': 'Enable ' + m.name, onclick: () => send('modToggle', { file: m.file, on: !m.on }) }, el('i'));
      const desc = [m.desc, m.author].filter(Boolean).join(' · ') || m.file;
      const card = el('div', { class: 'mod' + (m.on ? ' on' : ' off'), style: 'animation-delay:' + (i * 30) + 'ms' },
        sw, el('div', { class: 'kind' }, m.kind),
        el('div', { class: 'info' }, el('b', null, m.name), m.version ? el('span', { class: 'v' }, m.version) : null, el('small', { title: desc }, desc)),
        el('div', { class: 'meta' }, kb(m.size), el('br'), m.date),
        el('button', { class: 'icon-btn', title: 'Remove (to the Recycle Bin)', onclick: () => send('modRemove', { file: m.file }) }, icon('i-trash')));
      return card;
    }));
  }
  const foot = $('#modsFoot');
  foot.replaceChildren(...['Mods live in ',el('code', null, 'bin\\mods'), ', which both KXR runtimes read. A switched-off mod keeps its file with ',
    el('code', null, '.off'), ' added. Mods run inside the game with full access to your PC: install only mods you trust.',
    !on ? el('span', { style: 'color:var(--warn)' }, ' Mods are switched off: none load.') : null,
    S.mods.elsewhere.length ? el('span', null, ' Also loaded, managed by hand: ', S.mods.elsewhere.join(', '), '.') : null].filter(Boolean));
}
const kb = n => n > 1048576 ? (n / 1048576).toFixed(1) + ' MB' : Math.max(1, Math.round(n / 1024)) + ' KB';

// Files dragged onto the window install as mods.
let dragDepth = 0;
const hasFiles = e => e.dataTransfer && Array.from(e.dataTransfer.types || []).includes('Files');
addEventListener('dragenter', e => { if (!hasFiles(e)) return; e.preventDefault(); dragDepth++; $('#drop').hidden = false; });
addEventListener('dragleave', e => { if (!hasFiles(e)) return; if (--dragDepth <= 0) { dragDepth = 0; $('#drop').hidden = true; } });
addEventListener('dragover', e => { if (hasFiles(e)) { e.preventDefault(); e.dataTransfer.dropEffect = 'copy'; } });
addEventListener('drop', e => {
  if (!hasFiles(e)) return;
  e.preventDefault(); dragDepth = 0; $('#drop').hidden = true;
  const files = Array.from(e.dataTransfer.files);
  if (!files.length) return;
  if (bridge && bridge.postMessageWithAdditionalObjects) bridge.postMessageWithAdditionalObjects({ t: 'modsDrop' }, files);
  go('mods');
});

/* ------------------------------------------------------------ setup */
let setupBase = null, setupName = '';
const displayOptions = ['resolution', 'display_mode', 'hdr', 'hdr_paper_white', 'hdr_peak'];
const renderOptions = ['upscaler', 'upscaler_mode', 'sharpening', 'frame_generator', 'frame_generation'];
function setupRow(k) {
  const o = schema[k], v = setupBase[k];
  const title = S.easyLabels[k] || o.l;
  const defaultLabel = short(labelOf(k, v));
  const help = renderOptions.includes(k)
    ? el('button', { class: 'preset-default', disabled: val(k) === v,
        title: 'Restore ' + defaultLabel, onclick: () => set(k, v) },
        (setupName ? "Preset’s default" : 'Starting value') + ' · ' + defaultLabel)
    : el('small', null, o.h.split(/(?<=\.)\s/)[0]);
  return el('div', { class: 'setup-row', 'data-setting': k },
    el('div', { class: 'lab' }, el('b', null, title), help, graphicsNote(k)), control(o, true));
}
function openSetup(canClose) {
  setupBase = null;
  setupName = '';
  send('storageInfo');
  setupOpen = true; setupCanClose = canClose; setupStep = 0;
  $('#setup').hidden = false;
  $('#setupClose').hidden = !canClose;
  renderSetup();
}
function closeSetup() { setupOpen = false; $('#setup').hidden = true; }
$('#setupClose').addEventListener('click', closeSetup);
$('#setupBack').addEventListener('click', () => { if (setupStep > 0) { setupStep--; renderSetup(); } });
$('#setupNext').addEventListener('click', () => {
  if (setupStep < 2) {
    if (setupStep === 1 && !setupBase) {
      setupBase = { ...S.values };
      setupName = selectedPreset() || '';
    }
    setupStep++; renderSetup(); return;
  }
  set('setup_done', '1');
  closeSetup();
  go('play');
  toast('All set. Press Play when you are ready.', 'ok');
});

function renderSetup() {
  $$('#steps li').forEach(li => { const n = +li.dataset.step; li.className = n === setupStep ? 'on' : n < setupStep ? 'done' : ''; });
  $('#setupBack').style.visibility = setupStep ? 'visible' : 'hidden';
  const body = $('#setupBody');
  const top = body.dataset.step === String(setupStep) ? body.scrollTop : 0;
  body.dataset.step = setupStep;
  const g = S.game;
  const next = $('#setupNext');
  if (setupStep === 0) {
    const ck = (ok, t, hint) => el('div', { class: 'check ' + (ok ? 'ok' : g.dir ? 'bad' : '') }, el('i', null, icon(ok ? 'i-check' : 'i-x')), t, el('small', null, hint));
    body.replaceChildren(
      el('h2', null, "Where's the game?"),
      el('p', null, 'Point KXR at your unpacked game: pick game_scarlett_master.exe. Your files stay where they are.'),
      el('div', { class: 'findbox' }, el('span', { class: 'p' + (g.dir ? '' : ' empty'), title: g.dir }, g.dir || 'No folder chosen yet'),
        el('button', { class: 'btn ' + (g.exe ? '' : 'primary'), onclick: () => send('pickGame') }, icon('i-folder'), g.exe ? 'Change' : 'Find the game')),
      el('div', { class: 'checks' },
        ck(g.exe, 'Game program', 'game_scarlett_master.exe'),
        ck(g.manifest, 'Game manifest', 'MicrosoftGame.config'),
        ck(g.shaders, 'Shader archive', 'shaders.rpf'),
        ck(g.appdata, 'Base archive', 'appdata0.rpf'),
        ck(g.ttdb, 'Graphics database', 'ttdb_graphics.ttpf'),
        el('div', { class: 'check ' + (g.runtime ? 'ok' : 'bad') }, el('i', null, icon(g.runtime ? 'i-check' : 'i-x')), 'KXR runtime', el('small', null, 'bin\\kxr37-n7.exe'))),
      el('p', { class: 'muted' }, 'Already have compatible saves? ', el('button', { class: 'link', onclick: () => send('importSaves') }, 'Import saves from a folder'), '.'));
    next.textContent = 'Continue';
    body.append(storagePanel(true));
    next.disabled = !g.ok || storageBusy;
  } else if (setupStep === 1) {
    body.replaceChildren(el('h2', null, 'Presets'),
      el('p', null, 'Pick a preset or continue with your current settings. Your resolution stays the same.'),
      presetCards(),
      el('h3', null, 'Your presets'),
      S.preset.custom.length ? el('div', { class: 'customs' }, S.preset.custom.map(n =>
        el('button', { class: 'cpill' + (S.preset.activeCustom === n ? ' on' : ''), onclick: () => {
          if (S.running) return toast('Close the game first.', 'info');
          setupBase = null;
          send('presetLoad', { name: n });
        } }, n))) : el('p', null, 'Name and save your own presets in Easy or Advanced.'));
    next.textContent = 'Continue';
    next.disabled = false;
  } else {
    if (!setupBase) setupBase = { ...S.values };
    body.replaceChildren(el('h2', null, 'Display & graphics'),
      el('p', null, [S.screen ? 'Display ' + S.screen.replace('x', ' × ') : '', setupName ? 'Preset · ' + setupName : 'Current settings'].filter(Boolean).join('     /     ')),
      ...displayOptions.map(setupRow),
      el('h3', null, 'Upscaling & frame generation'),
      ...renderOptions.map(setupRow),
      el('h3', null, 'Launcher'), setupRow('after_launch'));
    next.textContent = setupCanClose && val('setup_done') === '1' ? 'Done' : 'Finish setup';
    next.disabled = false;
  }
  body.scrollTop = top;
}

/* ------------------------------------------------------------ toasts */
function toast(text, kind) {
  const t = el('div', { class: 'toast ' + (kind || 'info') }, el('span', null, text));
  $('#toasts').append(t);
  setTimeout(() => { t.classList.add('out'); setTimeout(() => t.remove(), 320); }, kind === 'error' ? 7000 : 3800);
  t.addEventListener('click', () => t.remove());
}

/* ------------------------------------------------------------ backdrop */
// The player's own pictures (<Kestrel>\art) if there are any, else a dusk
// skyline over the water drawn here: no artwork ships with the launcher.
let slideTimer = null;
function backdrop() {
  if (S && S.art && S.art.length) {
    $('#sky').style.display = 'none';
    const box = $('#slides');
    if (!box.children.length) {
      S.art.forEach(n => box.append(el('div', { style: 'background-image:url("art/' + encodeURIComponent(n) + '")' })));
      let i = 0;
      box.children[0].classList.add('on');
      if (S.art.length > 1) slideTimer = setInterval(() => {
        box.children[i].classList.remove('on'); i = (i + 1) % box.children.length; box.children[i].classList.add('on');
      }, 9000);
    }
    return;
  }
  drawSky();
}

function rng(seed) { return () => { seed |= 0; seed = seed + 0x6D2B79F5 | 0; let t = Math.imul(seed ^ seed >>> 15, 1 | seed); t = t + Math.imul(t ^ t >>> 7, 61 | t) ^ t; return ((t ^ t >>> 14) >>> 0) / 4294967296; }; }

function drawSky() {
  const c = $('#sky');
  const W = innerWidth, H = innerHeight, dpr = Math.min(devicePixelRatio || 1, 2);
  c.width = Math.round(W * dpr); c.height = Math.round(H * dpr);
  const g = c.getContext('2d');
  g.setTransform(dpr, 0, 0, dpr, 0, 0);
  const hz = Math.round(H * 0.66);
  const sx = W * 0.71, sr = Math.max(46, H * 0.085), sy = hz + sr * 0.35;

  // Sky
  let gr = g.createLinearGradient(0, 0, 0, hz);
  gr.addColorStop(0, '#07060c'); gr.addColorStop(.32, '#120c21'); gr.addColorStop(.58, '#2f1233');
  gr.addColorStop(.78, '#7a2645'); gr.addColorStop(.91, '#d24c3f'); gr.addColorStop(1, '#ff9a48');
  g.fillStyle = gr; g.fillRect(0, 0, W, hz + 1);

  // Glow of the setting sun
  g.globalCompositeOperation = 'screen';
  gr = g.createRadialGradient(sx, sy, 0, sx, sy, W * 0.6);
  gr.addColorStop(0, 'rgba(255,190,120,.75)'); gr.addColorStop(.12, 'rgba(255,120,90,.35)'); gr.addColorStop(.4, 'rgba(160,40,90,.12)'); gr.addColorStop(1, 'rgba(0,0,0,0)');
  g.fillStyle = gr; g.fillRect(0, 0, W, hz);
  g.globalCompositeOperation = 'source-over';

  // Long, low clouds lit from below
  const r = rng(7);
  g.save();
  g.filter = 'blur(' + Math.max(3, H * 0.006) + 'px)';
  for (let i = 0; i < 22; i++) {
    const y = hz - Math.pow(r(), 1.6) * hz * 0.62 - 6;
    const w = W * (0.12 + r() * 0.42), x = r() * W * 1.2 - W * 0.1, h = 1.5 + r() * 6 * (1 - y / hz) + 1;
    const near = 1 - (hz - y) / (hz * 0.62);
    const warm = near * 0.9;
    g.fillStyle = 'rgba(' + Math.round(140 + 115 * warm) + ',' + Math.round(60 + 70 * warm) + ',' + Math.round(110 - 30 * warm) + ',' + (0.12 + r() * 0.3).toFixed(2) + ')';
    g.beginPath(); g.ellipse(x, y, w / 2, h, 0, 0, Math.PI * 2); g.fill();
  }
  g.restore();

  // Sun disk, cut by the horizon
  g.save();
  g.beginPath(); g.rect(0, 0, W, hz); g.clip();
  gr = g.createRadialGradient(sx, sy, 0, sx, sy, sr);
  gr.addColorStop(0, '#fff4dc'); gr.addColorStop(.55, '#ffd08a'); gr.addColorStop(.85, '#ff8f4f'); gr.addColorStop(1, 'rgba(255,110,70,0)');
  g.fillStyle = gr; g.beginPath(); g.arc(sx, sy, sr, 0, Math.PI * 2); g.fill();
  g.restore();

  // Skyline: a far, hazy layer and a near, dark one with lit windows
  const beacons = [];
  const lights = [];
  const city = (seed, color, scale, minH, maxH, windows) => {
    const q = rng(seed);
    let x = -10;
    g.fillStyle = color;
    while (x < W + 10) {
      const w = (8 + q() * 26) * scale;
      const center = Math.exp(-Math.pow((x / W - 0.33) / 0.15, 2)) + 0.55 * Math.exp(-Math.pow((x / W - 0.9) / 0.08, 2));
      const h = (minH + q() * 10 + center * q() * maxH * (0.45 + q() * 0.75)) * scale;
      g.fillRect(x, hz - h, w + 0.6, h + 1);
      if (h > maxH * 0.5 * scale && q() < 0.5) { const inset = w * (0.18 + q() * 0.2); g.fillRect(x + inset, hz - h - h * 0.08, w - inset * 2, h * 0.08 + 1); }
      if (h > maxH * 0.62 * scale && q() < 0.45) {
        g.fillRect(x + w / 2 - 0.6, hz - h - h * 0.22, 1.2, h * 0.22);
        beacons.push([x + w / 2, hz - h - h * 0.22]);
      }
      if (windows) for (let i = 0, n = Math.floor(h * w / 140); i < n; i++) {
        if (q() < 0.72) continue;
        lights.push([x + 2 + q() * (w - 4), hz - 3 - q() * (h - 6), q()]);
      }
      x += w + (q() < 0.2 ? q() * 14 * scale : 0);
    }
  };
  city(11, 'rgba(70,30,72,.75)', 0.8, 8, H * 0.2, false);
  g.fillStyle = 'rgba(255,140,90,.22)'; g.fillRect(0, hz - 2, W, 2);
  city(29, '#0d0a12', 1, 4, H * 0.17, true);
  for (const [x, y, t] of lights) {
    g.fillStyle = t < 0.82 ? 'rgba(255,196,130,' + (0.35 + t * 0.5).toFixed(2) + ')' : 'rgba(150,200,255,.6)';
    g.fillRect(x, y, 1.6, 1.6);
  }

  // Water
  gr = g.createLinearGradient(0, hz, 0, H);
  gr.addColorStop(0, '#2a1226'); gr.addColorStop(.25, '#140b18'); gr.addColorStop(1, '#060509');
  g.fillStyle = gr; g.fillRect(0, hz, W, H - hz);
  // Sky reflected, faint
  g.save(); g.globalAlpha = 0.18; g.translate(0, hz * 2); g.scale(1, -1);
  g.drawImage(c, 0, (hz - H * 0.22) * dpr, W * dpr, H * 0.22 * dpr, 0, hz - H * 0.22, W, H * 0.22);
  g.restore();
  // The sun's path on the water
  const w2 = rng(3);
  g.globalCompositeOperation = 'screen';
  for (let y = hz + 2; y < H; y += 2 + (y - hz) / 60) {
    const k = (y - hz) / (H - hz);
    const spread = sr * (0.9 + k * 3.2);
    for (let n = 0; n < 3 + k * 6; n++) {
      const len = (6 + w2() * 40) * (1 + k * 1.5), x = sx + (w2() - 0.5) * 2 * spread * Math.pow(w2(), 0.7);
      const a = (1 - k) * (0.25 + w2() * 0.55) * (1 - Math.abs(x - sx) / (spread * 1.2));
      if (a <= 0.02) continue;
      g.fillStyle = 'rgba(255,' + Math.round(150 + 70 * (1 - k)) + ',' + Math.round(90 + 50 * (1 - k)) + ',' + a.toFixed(2) + ')';
      g.fillRect(x - len / 2, y, len, 1 + k * 1.4);
    }
  }
  // Window lights reflected as broken vertical streaks
  for (const [x, , t] of lights) {
    if (t > 0.35) continue;
    for (let y = hz + 2; y < hz + (H - hz) * 0.35; y += 3) if (w2() < 0.55) {
      g.fillStyle = 'rgba(255,190,130,' + (0.12 * (1 - (y - hz) / ((H - hz) * 0.35))).toFixed(3) + ')';
      g.fillRect(x - 1, y, 3, 1);
    }
  }
  g.globalCompositeOperation = 'source-over';

  // Palms, close by on the left
  palm(g, W * 0.035, H + 20, H * 0.74, W * 0.07, 5);
  palm(g, W * 0.16, H + 30, H * 0.5, W * 0.045, 9);
  palm(g, W * -0.03, H + 10, H * 0.58, -W * 0.01, 13);

  // Aircraft warning lights on the tallest towers
  $$('.beacon').forEach(b => b.remove());
  beacons.sort((a, b) => a[1] - b[1]).slice(0, 3).forEach(([x, y], i) => {
    document.body.insertBefore(el('i', { class: 'beacon', style: 'left:' + (x - 2) + 'px;top:' + (y - 2) + 'px;animation-delay:' + (i * 0.7) + 's' }), $('#app'));
  });
}

function palm(g, x0, y0, h, lean, seed) {
  const q = rng(seed);
  const tx = x0 + lean, ty = y0 - h;
  const cx = x0 + lean * 0.15, cy = y0 - h * 0.55;
  g.fillStyle = '#050407';
  g.strokeStyle = '#050407';
  // Trunk: a tapered curve with ring marks
  const seg = 40, base = Math.max(9, h * 0.028), top = base * 0.45;
  const pt = t => [(1 - t) * (1 - t) * x0 + 2 * (1 - t) * t * cx + t * t * tx, (1 - t) * (1 - t) * y0 + 2 * (1 - t) * t * cy + t * t * ty];
  const left = [], right = [];
  for (let i = 0; i <= seg; i++) {
    const t = i / seg, [x, y] = pt(t), [x2, y2] = pt(Math.min(1, t + 0.01));
    const ang = Math.atan2(y2 - y, x2 - x) + Math.PI / 2, w = base + (top - base) * t;
    left.push([x + Math.cos(ang) * w / 2, y + Math.sin(ang) * w / 2]);
    right.push([x - Math.cos(ang) * w / 2, y - Math.sin(ang) * w / 2]);
  }
  g.beginPath();
  left.forEach(([x, y], i) => i ? g.lineTo(x, y) : g.moveTo(x, y));
  right.reverse().forEach(([x, y]) => g.lineTo(x, y));
  g.closePath(); g.fill();
  // Fronds
  const fronds = 11;
  for (let i = 0; i < fronds; i++) {
    const a = -Math.PI / 2 + (i / (fronds - 1) - 0.5) * Math.PI * 1.55 + (q() - 0.5) * 0.25;
    const len = h * (0.2 + q() * 0.1);
    const ex = tx + Math.cos(a) * len, droop = len * (0.35 + 0.45 * Math.abs(Math.cos(a)));
    const ey = ty + Math.sin(a) * len * 0.55 + droop;
    const mx = tx + Math.cos(a) * len * 0.55, my = ty + Math.sin(a) * len * 0.6 - len * 0.12;
    const at = t => [(1 - t) * (1 - t) * tx + 2 * (1 - t) * t * mx + t * t * ex, (1 - t) * (1 - t) * ty + 2 * (1 - t) * t * my + t * t * ey];
    g.lineWidth = Math.max(1.5, h * 0.006); g.lineCap = 'round';
    g.beginPath(); g.moveTo(tx, ty); g.quadraticCurveTo(mx, my, ex, ey); g.stroke();
    // Leaflets hang from the rib
    g.lineWidth = Math.max(1, h * 0.0032);
    for (let s = 0.12; s < 0.98; s += 0.045) {
      const [px, py] = at(s), [nx, ny] = at(s + 0.02);
      const dir = Math.atan2(ny - py, nx - px);
      const l = len * 0.2 * Math.sin(Math.PI * Math.min(1, s * 1.1)) + 2;
      for (const side of [-1, 1]) {
        const la = dir + side * 0.9 + 0.55;
        g.beginPath(); g.moveTo(px, py);
        g.quadraticCurveTo(px + Math.cos(dir + side * 0.6) * l * 0.5, py + Math.sin(dir + side * 0.6) * l * 0.5, px + Math.cos(la) * l, py + Math.sin(la) * l + l * 0.35);
        g.stroke();
      }
    }
  }
  // A few coconuts at the crown
  for (let i = 0; i < 3; i++) { g.beginPath(); g.arc(tx + (i - 1) * top * 0.9, ty + top * 0.9, top * 0.55, 0, Math.PI * 2); g.fill(); }
}

/* ------------------------------------------------------------ start */
const beaconCss = document.createElement('style');
beaconCss.textContent = '.beacon{position:fixed;width:4px;height:4px;border-radius:50%;background:#ff3b3b;box-shadow:0 0 8px 2px rgba(255,50,50,.7);pointer-events:none;animation:blink 2.1s steps(1) infinite}' +
  '@keyframes blink{0%{opacity:1}12%{opacity:.08}100%{opacity:.08}}body.inside .beacon{opacity:0!important;animation:none}';
document.head.append(beaconCss);
resetHelp();
send('ready');

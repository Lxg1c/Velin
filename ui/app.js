'use strict';

const $ = (selector, root = document) => root.querySelector(selector);
const $$ = (selector, root = document) => [...root.querySelectorAll(selector)];
const app = $('#app');
const dialog = $('#dialog');
const notice = $('#notice');

// Only trusted markup goes in templates. Escape every string from users or the bridge.
const escapeText = text => String(text ?? '').replace(/[&<>"']/g, c => ({
  '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;'
})[c]);

const glyphs = {
  add: 'M12 5v14M5 12h14',
  close: 'M6 6l12 12M6 18 18 6',
  back: 'm10 5-7 7 7 7M3 12h18',
  next: 'm9 6 6 6-6 6',
  lock: 'M7 10V7a5 5 0 0 1 10 0v3M6 10h12q2 0 2 2v7q0 2-2 2H6q-2 0-2-2v-7q0-2 2-2ZM12 14v3',
  search: 'M18 10.5a7.5 7.5 0 1 1-15 0 7.5 7.5 0 0 1 15 0ZM16 16l5 5',
  cloud: 'M7.5 19a5.5 5.5 0 0 1-1.6-10.8A7 7 0 0 1 19.5 10 4.65 4.65 0 0 1 18 19Z',
  wifi: 'M2 8q10-9 20 0M5.5 12q6.5-6 13 0M9 16q3-3 6 0M12 20h.01',
  qr: 'M3 3h7v7H3zM14 3h7v7h-7zM3 14h7v7H3zM14 14h3v3h4m-7 0v4h3m4-7h.01M21 21h.01',
  download: 'M12 3v12m-5-5 5 5 5-5M4 16v3q0 2 2 2h12q2 0 2-2v-3',
  sync: 'M3 11a9 9 0 0 1 15-6l3 3m0-5v5h-5M21 13a9 9 0 0 1-15 6l-3-3m0 5v-5h5',
  settings: 'M9.6 2h4.8l.6 2.8 1.8 1 2.7-.8 2.3 4-2.1 2v2l2.1 2-2.3 4-2.7-.8-1.8 1-.6 2.8H9.6L9 19.2l-1.8-1-2.7.8-2.3-4 2.1-2v-2L2.2 9l2.3-4 2.7.8 1.8-1ZM15.5 12a3.5 3.5 0 1 1-7 0 3.5 3.5 0 0 1 7 0Z',
  copy: 'M11 9h8q2 0 2 2v8q0 2-2 2h-8q-2 0-2-2v-8q0-2 2-2ZM15 5q0-2-2-2H5Q3 3 3 5v8q0 2 2 2',
  edit: 'm15 5 4 4M4 16 16.5 3.5a2.83 2.83 0 1 1 4 4L8 20l-5 1Z',
  trash: 'M3 6h18M9 6V3h6v3m-10 0 1 13q.15 2 2 2h8q1.85 0 2-2l1-13m-9 4v7m4-7v7',
  key: 'M10.8 10.4a5.5 5.5 0 1 1 3 3L12 15v2H9v2H7v2H3v-3ZM17 7h.01',
  mail: 'M5 5h14q2 0 2 2v10q0 2-2 2H5q-2 0-2-2V7q0-2 2-2ZM3 7l9 6 9-6',
  user: 'M16 7a4 4 0 1 1-8 0 4 4 0 0 1 8 0ZM4 21c0-9 16-9 16 0',
  field: 'M8 3H6q-2 0-2 2v14q0 2 2 2h12q2 0 2-2V5q0-2-2-2ZM8 8h8M8 12h8M8 16h4',
  hide: 'M3 3l18 18M6.3 6.4Q3.5 8.3 1 12q8 11.6 16.7 5.6M10 4.5q7-1 13 7.5-1.3 2-2.4 3.1M9.9 9.9a3 3 0 0 0 4.2 4.2',
  show: 'M1 12Q12-3 23 12 12 27 1 12ZM15 12a3 3 0 1 1-6 0 3 3 0 0 1 6 0Z',
  shield: 'M12 2 3.5 5v6q0 7.5 8.5 11 8.5-3.5 8.5-11V5ZM8.5 11.5l2.5 2.4 4.5-4.8',
  check: 'm4 12 5 5L20 6',
  alert: 'M22 12a10 10 0 1 1-20 0 10 10 0 0 1 20 0ZM12 7v6m0 4h.01',
  keyboard: 'M4 5h16q2 0 2 2v10q0 2-2 2H4q-2 0-2-2V7q0-2 2-2ZM6 9h.01M10 9h.01M14 9h.01M18 9h.01M6 12h.01M10 12h.01M14 12h.01M18 12h.01M8 15h8',
  dice: 'M7 3h10q4 0 4 4v10q0 4-4 4H7q-4 0-4-4V7q0-4 4-4ZM8 8h.1m7.9 0h.1m-4.1 4h.1M8 16h.1m7.9 0h.1',
  clock: 'M22 12a10 10 0 1 1-20 0 10 10 0 0 1 20 0ZM12 6v6l4 2',
  vault: 'M6 3h12q3 0 3 3v12q0 3-3 3H6q-3 0-3-3V6q0-3 3-3ZM15.5 12a3.5 3.5 0 1 1-7 0 3.5 3.5 0 0 1 7 0ZM12 7v1m0 8v1m-5-5h1m8 0h1'
};
function icon(name) {
  return `<svg class="icon" aria-hidden="true" viewBox="0 0 24 24" fill="none" stroke="currentColor"
    stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><path d="${glyphs[name]}"/></svg>`;
}

const logo = `<svg viewBox="0 0 64 64" class="logo" aria-hidden="true">
  <defs>
    <linearGradient id="l1" x2=".6" y2="1"><stop stop-color="#b0fff8"/><stop offset="1" stop-color="#4374ec"/></linearGradient>
    <linearGradient id="l2" x1="1" x2=".15" y2="1"><stop stop-color="#ddfffe"/><stop offset=".55" stop-color="#4ce2db"/><stop offset="1" stop-color="#6ac1ff"/></linearGradient>
  </defs>
  <path d="M4 10Q3 7 7 7H18Q21 7 23 11L38 44 31 58Q27 58 26 55Z" fill="url(#l1)"/>
  <path d="M30 58Q26 58 24 51L42 11Q44 7 48 7H58Q62 7 60 11L39 54Q37 58 34 58Z" fill="url(#l2)"/>
  <path d="M24 51 42 11Q44 7 48 7H58" fill="none" stroke="#fff" stroke-opacity=".6"/>
</svg>`;
const brand = `<div class="brand">${logo}Velin</div>`;

// Local marks only. Fetching favicons would leak the user's service names.
const marks = {
  steam: '<circle cx="16" cy="16" r="16" fill="#102640"/><path fill="none" stroke="white" stroke-width="3.1" d="m0 17 10.5 4.8m2.8-1.5 6-7"/><g stroke="white" fill="#102640"><circle cx="21" cy="11" r="6.5" stroke-width="2.1"/><circle cx="21" cy="11" r="4" stroke-width="1.1"/><circle cx="11.5" cy="22.3" r="4.3" stroke-width="1.8"/></g><path stroke="white" stroke-width="5.6" stroke-linecap="round" d="m6 19.9 5.4 2.4"/>',
  telegram: '<path fill="white" d="M4 15 26.4 6q2.25-1.05 1.9 1.2L24.8 25q-.48 2.35-2.8 1l-9-6.5L23 10q.7-.85-.4-.4l-12.5 8.1L4 16q-1.2-.54 0-1Z"/>',
  discord: '<path fill="white" fill-rule="evenodd" d="M4 22Q3 16 8 7l5-1 1 2h4l1-2 5 1q5 9 4 15l-6 3-2-3q-4 1-8 0l-2 3Zm10-6a2.3 2.7 0 1 0-4.6 0 2.3 2.7 0 1 0 4.6 0m8.6 0a2.3 2.7 0 1 0-4.6 0 2.3 2.7 0 1 0 4.6 0"/>',
  google: '<path stroke-width="5.4" fill="none" stroke="#4285f4" d="M16 16h10a10.5 10.5 0 0 1-4 8.4"/><path stroke-width="5.4" fill="none" stroke="#34a853" d="M22.4 24.2A10.5 10.5 0 0 1 6.5 20"/><path stroke-width="5.4" fill="none" stroke="#fbbc04" d="M6.5 20.6a10.5 10.5 0 0 1 0-9.2"/><path stroke-width="5.4" fill="none" stroke="#ea4335" d="M6.5 11.4a10.5 10.5 0 0 1 16.4-3.3"/>',
  spotify: '<path stroke="black" stroke-width="3" stroke-linecap="round" fill="none" d="M5 11q11-4 22 2M7 16q10-3.5 18 2M9 21q7-2 14 2"/>',
  microsoft: '<path fill="#f35325" d="M4 4h11v11H4z"/><path fill="#81bc06" d="M17 4h11v11H17z"/><path fill="#05a6f0" d="M4 17h11v11H4z"/><path fill="#ffba08" d="M17 17h11v11H17z"/>',
  netflix: '<path fill="#c60815" d="M9 4h5v24H9zm9 0h5v24h-5z"/><path fill="#fd0d20" d="M9 4h5l9 24h-5z"/>'
};
function avatar(title) {
  const name = title.trim().toLowerCase().split(/[^a-z]+/)[0];
  const mark = Object.hasOwn(marks, name) ? name : '';
  const fallback = ((title.codePointAt(0) || 0) + title.length) % 6;
  return `<span aria-hidden="true" class="avatar ${mark || 'color' + fallback}">${mark
    ? `<svg viewBox="0 0 32 32">${marks[mark]}</svg>`
    : escapeText(Array.from(title.trim())[0]?.toUpperCase() || '•')}</span>`;
}


let vault = { exists: true, unlocked: false, entries: [], sync: null };
let device = null;
let session = 0;
let sequence = 0;
let syncing = false;
let syncError = '';
let syncTime = '';
let selected = null;
let quickEntry = null;
let cursor = 0;
let noticeTimer;
let touched = 0;
const pending = new Map();
const cancelled = Symbol('locked');

function request(cmd, args = {}) {
  const id = ++sequence;
  return new Promise((resolve, reject) => {
    try {
      const payload = JSON.stringify({ id, cmd, ...args });
      if (payload.length > 4 * 1024 * 1024 && new TextEncoder().encode(payload).length > 16 * 1024 * 1024) {
        return reject('Размер запроса больше 16 МБ. Разделите данные на несколько записей или файлов.');
      }
      pending.set(id, { resolve, reject });
      (window.ipc || window.Velin).postMessage(payload);
    } catch {
      pending.delete(id);
      reject('Нет связи с приложением. Перезапустите Velin.');
    }
  });
}

window.receive = message => {
  if (message.event) {
    if (['quick', 'normal', 'locked'].includes(message.event)) start();
    return;
  }
  const task = pending.get(message.id);
  if (!task) return;
  pending.delete(message.id);
  if (message.ok) task.resolve(message.data);
  else task.reject(message.error || 'Не удалось выполнить действие.');
};

function clearSession() {
  session++;
  pending.forEach(task => task.reject(cancelled));
  pending.clear();
  vault = { exists: vault.exists, unlocked: false, entries: [], sync: null };
  syncing = false;
  syncError = syncTime = '';
  selected = quickEntry = null;
  quickSearch = '';
  cursor = 0;
  app.replaceChildren();
  hideModal();
  clearTimeout(noticeTimer);
  notice.replaceChildren();
  notice.className = '';
}

async function start() {
  clearSession();
  try {
    const [platform, state] = await Promise.all([request('platform'), request('state')]);
    device = platform;
    vault = state;
    render();
    if (device.hotkeyError && !device.quick) alertUser('Сочетание занято. Выберите другое в настройках.', true);
    if (vault.unlocked) autoSync();
  } catch (error) {
    if (error !== cancelled) {
      app.innerHTML = `<section class="glass auth">${brand}<p>${escapeText(error)}</p>
        <button class="primary" data-act="retry">Повторить</button></section>`;
    }
  }
}

function handleError(error, inline = true) {
  if (error === cancelled) return;
  if (error === 'Хранилище заблокировано.') {
    start();
    return;
  }
  const area = inline && (dialog.open ? $('.error', dialog) : $('.error', app));
  if (!area) return alertUser(error, true);
  area.textContent = error;
  area.scrollIntoView({ block: 'nearest' });
}
function alertUser(message, warning = false) {
  clearTimeout(noticeTimer);
  notice.className = warning ? 'shown warning' : 'shown';
  notice.innerHTML = icon(warning ? 'alert' : 'check') + '<span></span>';
  $('span', notice).textContent = message;
  noticeTimer = setTimeout(() => { notice.className = ''; }, warning ? 5500 : 3000);
}
function focusInput(selector) {
  if (device.os !== 'android') $(selector)?.focus({ preventScroll: true });
}

function hideModal() {
  endDialog();
  if (dialog.open) dialog.close();
  dialog.replaceChildren();
}
function modal(title, contents, css = '') {
  endDialog();
  dialog.className = 'glass ' + css;
  dialog.innerHTML = `<header><h2 id="modal-title">${escapeText(title)}</h2>
    ${tool('dismiss', 'close', 'Закрыть')}</header>
    ${contents}`;
  if (!dialog.open) dialog.showModal();
  dialog.scrollTop = 0;
}
function endDialog() {
  dialog.onkeydown = null;
  if ($('#pairing')) {
    clearInterval(pairTicker);
    request('cancelPair').catch(() => {});
  }
  if ($('#import')) {
    request('cancelCsv').catch(() => {});
  }
}

function tool(action, glyph, hint, extra = '') {
  return `<button type="button" class="tool" data-act="${action}" title="${escapeText(hint)}"
    aria-label="${escapeText(hint)}" ${extra}>${icon(glyph)}</button>`;
}
function kbd(hotkey) {
  return hotkey.split('+').map(part => `<kbd>${escapeText(part)}</kbd>`).join('');
}
function secretInput(id, label, autocomplete = 'new-password') {
  return `<div class="textbox"><label for="${id}">${label}</label>
    <div class="input-row"><input required type="password" id="${id}" autocomplete="${autocomplete}">
    ${tool('eye', 'show', 'Показать')}</div></div>`;
}
function cloudInputs() {
  return `<label class="textbox">Путь к файлу на WebDAV
    <input required type="url" autocomplete="off" id="url" placeholder="https://cloud.example/dav/velin.bin"></label>
    <label class="textbox">Логин WebDAV<input required id="login" autocomplete="off"></label>
    ${secretInput('password', 'Пароль приложения WebDAV', 'off')}`;
}
function cloudArgs() {
  return { url: $('#url').value.trim(), login: $('#login').value.trim(), password: $('#password').value };
}
function lanInputs() {
  return `<label class="textbox">IP-адрес главного устройства
    <input required id="address" autocomplete="off" placeholder="192.168.1.23"></label>
    ${secretInput('code', 'Код подключения · 26 символов', 'off')}`;
}
function lanArgs() {
  return { address: $('#address').value.trim(), code: $('#code').value.replace(/[\s-]/g, '') };
}
const lanHelp = 'В одной доверенной сети откройте настройки Velin на главном устройстве. Включите раздачу по Wi-Fi. Для каждой попытки нужен новый код.';
async function scanQr(button) {
  button.disabled = true;
  try {
    const raw = await request('scanQr');
    if (!button.isConnected) return;
    const match = typeof raw === 'string' && /^velin:1:((?:\d{1,3}\.){3}\d{1,3}):([A-Z2-7]{26})$/.exec(raw);
    if (!match || match[0] !== raw || match[1].split('.').some(n => Number(n) > 255 || String(Number(n)) !== n))
      return handleError('Не удалось распознать код Velin. Попробуйте ещё раз или введите данные вручную.');
    $('#address').value = match[1];
    $('#code').value = match[2];
    $('.error', app).textContent = '';
    $('#master').focus();
  } finally { button.disabled = false; }
}
const errorArea = '<div role="alert" class="error"></div>';
function render() {
  document.body.classList.toggle('compact', device.quick);
  if (!vault.unlocked) auth();
  else if (device.quick) picker();
  else home();
}

function auth(join = '') {
  const creating = !vault.exists && !join;
  const lan = join === 'joinLan';
  const title = creating ? 'Создайте хранилище' : lan ? 'Подключение по Wi-Fi' : join ? 'Подключить WebDAV' : 'Хранилище закрыто';
  app.innerHTML = `<section class="auth glass">
    ${device.quick ? tool('hide', 'close', 'Закрыть (Esc)') : ''}
    ${brand}
    <h1>${title}</h1>
    <p>${creating ? 'Придумайте уникальную фразу от 12 символов. Без неё вернуть доступ не получится.'
      : lan ? lanHelp : join ? 'Укажите адрес существующего файла и введите его мастер-пароль.'
      : device.quick ? 'Введите мастер-пароль для быстрой вставки.' : 'Введите мастер-пароль для доступа к записям.'}</p>
    <form id="auth" autocomplete="off">
      ${lan && device.os === 'android' ? `<button class="soft" type="button" data-act="scanQr">${icon('qr')} Сканировать QR-код</button>` : ''}
      ${lan ? lanInputs() : join ? cloudInputs() : ''}
      ${secretInput('master', 'Мастер-пароль', creating ? 'new-password' : 'off')}
      ${creating ? secretInput('confirm', 'Повторите мастер-пароль') : ''}
      ${errorArea}
      <button class="primary" type="submit">${creating ? 'Создать хранилище' : join ? 'Подключить' : 'Открыть'} ${icon('next')}</button>
    </form>
    ${vault.exists ? '' : join ? `<button class="link" data-act="create">Создать новое</button>` :
      `<button class="soft join" data-act="joinLan">${icon('wifi')} Подключить по Wi-Fi</button>
       <button class="link subdued" data-act="join">Открыть файл на WebDAV</button>`}
    </section>`;
  focusInput(lan ? '#address' : join ? '#url' : '#master');
  $('#auth').onsubmit = event => {
    event.preventDefault();
    const master = $('#master').value;
    if (creating && Array.from(master).length < 12)
      return handleError('Мастер-пароль должен содержать минимум 12 символов.');
    if (creating && master !== $('#confirm').value)
      return handleError('Пароли не совпадают.');
    const args = lan ? { ...lanArgs(), master } : join ? { ...cloudArgs(), master } : { master };
    submit(event.target, async () => {
      vault = await request(creating ? 'create' : join || 'unlock', args);
      render();
      if (!creating && !join) autoSync();
    });
  };
}

async function submit(form, action) {
  if (form.getAttribute('aria-busy') === 'true') return;
  form.setAttribute('aria-busy', 'true');
  const controls = $$('button:enabled, input:enabled, textarea:enabled', form.closest('section.auth') || form);
  controls.forEach(node => { node.disabled = true; });
  const area = $('.error', form);
  if (area) area.textContent = '';
  try { await action(); }
  catch (error) { handleError(error); }
  finally {
    form.removeAttribute('aria-busy');
    controls.forEach(node => { node.disabled = false; });
  }
}

function toggleEye(button) {
  const input = $('input', button.closest('.input-row'));
  const hidden = input.type === 'password';
  input.type = hidden ? 'text' : 'password';
  button.innerHTML = icon(hidden ? 'hide' : 'show');
  button.title = hidden ? 'Скрыть' : 'Показать';
  button.setAttribute('aria-label', button.title);
}

function searchBox() {
  return `<div class="search">${icon('search')}<input type="search" id="search" aria-label="Поиск сервиса или аккаунта" placeholder="Сервис или аккаунт" autocomplete="off">
    ${device.os === 'android' || device.quick ? '' : `<span>${kbd(device.os === 'macos' ? '⌘+K' : 'Ctrl+K')}</span>`}</div>`;
}

const duplicateNames = new WeakMap();
function accountKey(item) {
  return item.name.toLowerCase() + '\0' + (item.account || '').toLowerCase();
}
function displayName(entry) {
  let names = duplicateNames.get(vault.entries);
  if (!names) {
    const seen = new Set();
    names = new Set();
    for (const item of vault.entries) {
      const key = accountKey(item);
      if (seen.has(key)) names.add(key);
      seen.add(key);
    }
    duplicateNames.set(vault.entries, names);
  }
  return names.has(accountKey(entry)) ? entry.name + ' · ' + entry.id.slice(0, 6) : entry.name;
}
function accountTitle(entry) {
  return [displayName(entry), entry.account].filter(Boolean).join(' · ');
}
function accountSubtitle(entry) {
  return entry.account ? `<small class="account" dir="auto" title="${escapeText(entry.account)}">${escapeText(entry.account)}</small>` : '';
}
function matches() {
  const query = $('#search')?.value.trim().toLowerCase();
  if (!query) return vault.entries;
  const words = query.split(/\s+/);
  return vault.entries.filter(item => {
    const text = accountTitle(item).toLowerCase();
    return words.every(word => text.includes(word));
  });
}
function plural(count) {
  const mod = count % 10, tens = count % 100;
  const suffix = tens >= 11 && tens <= 14 ? 'полей' : mod === 1 ? 'поле' : mod > 1 && mod < 5 ? 'поля' : 'полей';
  return count + ' ' + suffix;
}
function fieldIcon(field) {
  if (/email|e-mail|почт/i.test(field.label)) return 'mail';
  if (/код|code|pin/i.test(field.label)) return 'shield';
  if (/login|логин|user|имя/i.test(field.label)) return 'user';
  return field.secret ? 'key' : 'field';
}
function service(item, index, active) {
  return `<button class="service ${active ? 'active' : ''}" data-act="select" data-i="${index}" aria-current="${!!active}">
    ${avatar(item.name)}<span class="label"><strong dir="auto">${escapeText(displayName(item))}</strong>
    ${accountSubtitle(item) || `<small>${plural(item.fields.length)}</small>`}</span>${icon('next')}</button>`;
}
function emptySearch() {
  return `<p class="empty-search">Сервисов с таким названием нет</p>`;
}

function home() {
  app.innerHTML = `<div id="home">
    <header class="top">${brand}<div class="bar">
      <button id="sync" data-act="sync"></button>
      ${tool('settings','settings','Настройки')}
      ${tool('lock','lock','Заблокировать')}
    </div></header>
    <div class="panes">
      <section class="glass directory">
        <header><h1>Сервисы</h1><span id="total"></span>${tool('add','add','Добавить сервис')}</header>
        ${searchBox()}
        <div id="services" class="scroll"></div>
      </section>
      <section class="glass" id="detail"></section>
    </div>
  </div>`;
  paintSync();
  $('#search').oninput = () => updateHome();
  updateHome();
}

function updateHome() {
  const items = matches();
  $('#total').textContent = vault.entries.length;
  const current = items.find(item => item.id === selected);
  const entry = current || items[0];
  selected = entry?.id ?? null;
  $('#services').innerHTML = items.length ? items.map((item, index) => service(item, index, item.id === selected)).join('')
    : vault.entries.length ? emptySearch() : `<p class="empty-search">Пока нет записей</p>
      <button class="link" data-act="add">${icon('add')} Добавить сервис</button>`;
  showDetail(entry);
}

function showDetail(entry) {
  const pane = $('#detail');
  if (!entry) {
    $('.panes').classList.remove('view-entry');
    pane.innerHTML = `<div class="empty"><span>${icon(vault.entries.length ? 'search' : 'vault')}</span>
      <h2>${vault.entries.length ? 'Нет совпадений' : 'Добавьте первый сервис'}</h2>
      <p>${vault.entries.length ? 'Попробуйте другое название.' : 'Сохраните логин, пароль и коды восстановления в одной записи.'}</p>
      <button class="primary" data-act="add">${icon('add')} Добавить сервис</button></div>`;
    return;
  }
  pane.innerHTML = `
    <header class="detail-title">${tool('back','back','К списку')}
      ${avatar(entry.name)}
      <div class="label"><h2 dir="auto">${escapeText(displayName(entry))}</h2>${accountSubtitle(entry)}</div>
      <button class="soft" data-act="edit" aria-label="Изменить" title="Изменить">${icon('edit')} <span>Изменить</span></button>
    </header>
    <div class="scroll fields">
    ${displayName(entry) !== entry.name ? '<p>Укажите разные подписи аккаунтов, чтобы различать записи этого сервиса.</p>' : ''}
    ${entry.fields.map((field, index) => `
      <div class="field" data-i="${index}">
        <div class="field-icon">${icon(fieldIcon(field))}</div>
        <div class="label">
          <strong dir="auto">${escapeText(field.label)}</strong>
          <div class="value" aria-label="Значение скрыто">••••••••••</div>
        </div>
        ${tool('reveal', 'show', 'Показать')}
        ${tool('copy', 'copy', 'Скопировать')}
      </div>`).join('')}
    </div>
    ${device.os === 'android' ? `<footer>${icon('clock')} Очистим буфер через 30 с, если Android разрешит</footer>` :
      `<footer>${icon('keyboard')} Быстрая вставка <button class="keys" data-act="settings" title="Настроить сочетание">${device.hotkeyError ? 'Настроить' : kbd(device.hotkey)}</button></footer>`}`;
}

function currentEntry() {
  return vault.entries.find(item => item.id === selected);
}
async function reveal(button) {
  const row = button.closest('.field');
  const target = $('.value', row);
  function hide() {
    target.textContent = '••••••••••';
    target.setAttribute('aria-label', 'Значение скрыто');
    target.classList.remove('exposed');
    button.innerHTML = icon('show');
    button.title = 'Показать';
    button.setAttribute('aria-label', button.title);
    clearTimeout(Number(button.dataset.timer));
  }
  if (target.classList.contains('exposed')) return hide();
  button.disabled = true;
  try {
    const value = await request('reveal', { entry: selected, revision: currentEntry().revision, index: Number(row.dataset.i) });
    if (!row.isConnected) return;
    target.textContent = value;
    target.removeAttribute('aria-label');
    target.classList.add('exposed');
    button.innerHTML = icon('hide');
    button.title = 'Скрыть';
    button.setAttribute('aria-label', button.title);
    button.dataset.timer = setTimeout(hide, 15000);
  } finally { button.disabled = false; }
}


function addField({label = '', secret = true, value = ''} = {}) {
  const block = document.createElement('div');
  block.className = 'edit-field';
  block.innerHTML = `
    <div class="field-head">
      <input class="field-name" placeholder="Название поля" aria-label="Название поля" required maxlength="128" autocomplete="off">
      <label class="sensitive"><input type="checkbox" ${secret ? 'checked' : ''}> Скрывать</label>
      ${tool('remove','close','Убрать поле')}
    </div>
    <div class="input-row">
      <input class="field-value" type="${secret ? 'password' : 'text'}" required
        aria-label="Значение поля" placeholder="Значение" autocomplete="new-password" maxlength="8192">
      ${tool('generate','dice','Сгенерировать пароль')}
      ${tool('eye', secret ? 'show' : 'hide', secret ? 'Показать' : 'Скрыть')}
    </div>`;
  $('.field-name', block).value = label;
  const multi = /[\r\n]/.test(value);
  if (multi) {
    // Single-line inputs strip CR/LF. Preserve every byte of unedited CSV notes.
    const row = $('.input-row', block);
    row.innerHTML = `<span class="mask">Несколько строк</span>
      <textarea class="field-value" rows="3" aria-label="Значение поля" autocomplete="off"></textarea>
      <button type="button" class="tool" aria-label="Показать"></button>`;
    const area = $('textarea', row);
    area.value = value;
    const initial = area.value;
    block.readValue = () => area.value === initial ? value : area.value;
    const eye = $('button', row);
    block.mask = hidden => {
      area.hidden = hidden;
      $('.mask', row).hidden = !hidden;
      eye.innerHTML = icon(hidden ? 'show' : 'hide');
      eye.title = hidden ? 'Показать' : 'Скрыть';
      eye.setAttribute('aria-label', eye.title);
    };
    eye.onclick = () => block.mask(!area.hidden);
    block.mask(secret);
  } else {
    $('.field-value', block).value = value;
    block.readValue = () => $('.field-value', block).value;
  }
  $('input[type=checkbox]', block).onchange = e => {
    if (multi) return block.mask(e.target.checked);
    const hidden = $('.field-value', block).type === 'password';
    if (e.target.checked !== hidden) toggleEye($('[data-act=eye]', block));
  };
  $('#edit-fields').append(block);
  return block;
}
async function generate(button) {
  const row = button.closest('.input-row');
  const input = $('input', row);
  if (input.value && !button.classList.contains('armed')) {
    button.classList.add('armed');
    button.innerHTML = icon('check');
    button.title = 'Подтвердить замену';
    handleError('Нажмите ещё раз, чтобы заменить значение новым паролем.');
    setTimeout(() => {
      button.classList.remove('armed');
      button.innerHTML = icon('dice');
      button.title = 'Сгенерировать пароль';
      if (row.isConnected && $('.error', dialog).textContent.startsWith('Нажмите ещё раз')) $('.error', dialog).textContent = '';
    }, 3500);
    return;
  }
  const value = await request('generate');
  if (!row.isConnected) return;
  $('.error', dialog).textContent = '';
  $('input[type=checkbox]', row.parentElement).checked = true;
  if (input.type !== 'password') toggleEye($('[data-act=eye]', row));
  button.classList.remove('armed');
  button.innerHTML = icon('dice');
  button.title = 'Сгенерировать пароль';
  input.value = value;
}

function editor(item = null) {
  modal(item ? 'Изменить сервис' : 'Новый сервис',
    `<form id="edit" autocomplete="off">
      <div class="entry-head">
        <label class="textbox">Название сервиса
          <input id="name" required maxlength="128" placeholder="Например, Steam" autocomplete="off">
        </label>
        <label class="textbox">Подпись аккаунта
          <input id="account" maxlength="128" placeholder="Личный, Работа (необязательно)" autocomplete="off">
        </label>
      </div>
      <div id="edit-fields"></div>
      <button type="button" class="link" data-act="field">${icon('add')} Добавить поле</button>
      ${errorArea}
      <div class="actions">
        ${item ? `<button type="button" class="danger" data-act="delete">${icon('trash')} Удалить</button>` : ''}
        <button type="submit" class="primary">Сохранить</button>
      </div>
    </form>`, 'editor');
  $('#name').value = item?.name || '';
  $('#account').value = item?.account || '';
  const defaults = [{ label: 'Email', secret: false }, { label: 'Пароль', secret: true }];
  (item?.fields || defaults).forEach(addField);
  focusInput('#name');
  $('#edit').onsubmit = event => {
    event.preventDefault();
    const name = $('#name').value.trim();
    const account = $('#account').value.trim();
    const fields = $$('.edit-field').map(block => ({
      label: $('.field-name', block).value.trim(),
      value: block.readValue(),
      secret: $('input[type=checkbox]', block).checked
    }));
    if (!name || !fields.length || fields.some(f => !f.label)) return handleError('Укажите название сервиса и хотя бы одно поле с названием.');
    if (fields.some(f => !f.value)) return handleError('Заполните или удалите пустые поля.');
    submit(event.target, async () => {
      const known = new Set(vault.entries.map(e => e.id));
      vault = await request('save', { entry: item?.id ?? null, revision: item?.revision, name, account, fields });
      selected = item?.id ?? vault.entries.find(e => !known.has(e.id))?.id;
      hideModal();
      $('#search').value = '';
      updateHome();
      $('#services .active')?.scrollIntoView({block:'nearest'});
      $('.panes').classList.add('view-entry');
      autoSync();
    });
  };
  if (item) $('[data-act=delete]').onclick = () => askDelete(item.id, item.revision, accountTitle(item));
}
function askDelete(entry, revision, name) {
  modal('Удалить сервис?', `<p>Запись «${escapeText(name)}» и все её поля будут удалены${vault.sync ? ' на всех подключённых устройствах' : ''}. Отменить удаление нельзя.</p>
    <form>${errorArea}<div class="actions">
      <button type="button" class="soft" data-act="dismiss">Отмена</button>
      <button class="primary remove" type="submit">Удалить</button>
    </div></form>`);
  $('form', dialog).onsubmit = event => {
    event.preventDefault();
    submit(event.target, async () => {
      vault = await request('delete', { entry, revision });
      hideModal();
      $('.panes').classList.remove('view-entry');
      updateHome();
      autoSync();
    });
  };
}

function paintSync() {
  const indicator = $('#sync');
  if (!indicator) return;
  const host = vault.sync?.mode === 'host';
  const wifi = host || vault.sync?.mode === 'lan';
  const label = syncing ? 'Синхронизация' : syncError ? 'Повторить' : host ? 'Раздача по Wi-Fi' : vault.sync ? 'Синхронизировать' : 'На устройстве';
  indicator.className = syncing ? 'syncing' : syncError ? 'warning' : vault.sync ? 'connected' : '';
  indicator.innerHTML = icon(syncError ? 'alert' : wifi && !syncing ? 'wifi' : vault.sync ? 'sync' : 'cloud') + `<span>${label}</span>`;
  indicator.title = syncError || syncTime || (vault.sync ? label : 'Настроить синхронизацию');
  indicator.setAttribute('aria-label', label);
  indicator.disabled = syncing;
}

async function autoSync(manual = false) {
  if (!vault.unlocked || !vault.sync || syncing || (dialog.open && !$('#pairing')) || quickEntry) return;
  const active = session;
  syncing = true;
  syncError = '';
  paintSync();
  try {
    const next = await request('sync');
    if (active !== session) return;
    if (!next.unlocked) return start();
    syncTime = 'Обновлено в ' + new Date().toLocaleTimeString('ru', { hour: '2-digit', minute: '2-digit' });
    const changed = JSON.stringify(next.entries) !== JSON.stringify(vault.entries);
    const paired = next.sync?.devices?.some(id => !vault.sync?.devices?.includes(id));
    vault = next;
    if ($('#pairing canvas') && (paired || next.sync?.pairing === false)) {
      if (paired) {
        hideModal();
        alertUser('Устройство подключено');
      } else {
        settings();
        handleError('Код недействителен. Запросите новый.');
      }
    }
    if (changed) {
      if (device.quick && !quickEntry) picker();
      else if (device.quick) return;
      else updateHome();
    }
    if (manual) alertUser('Данные синхронизированы');
  } catch (error) {
    if (active !== session || error === cancelled) return;
    if (error === 'Хранилище заблокировано.') return start();
    syncError = String(error);
    if (!device.quick || manual) alertUser(syncError, true);
  } finally {
    if (active === session) {
      syncing = false;
      paintSync();
    }
  }
}

function settings() {
  const android = device.os === 'android';
  modal('Настройки', `
    ${connectionPanel()}
    <div class="setting">
      <button class="soft" data-act="import">${icon('download')} Импорт паролей из CSV</button>
    </div>
    ${android ? '' : `<div class="setting">
      <h3>${icon('keyboard')} Быстрая вставка</h3>
      <p>Поставьте курсор в нужное поле, нажмите сочетание и выберите сервис.</p>
      ${device.hotkeyError ? '<p class="warning">Сочетание занято. Выберите другое.</p>' : ''}
      <button class="soft keys" data-act="shortcut">${kbd(device.hotkey)} ${icon('edit')}</button>
    </div>`}
    <div class="setting">
      <h3>${icon('shield')} Защита</h3>
      <p>Автоблокировка через 5 минут бездействия. Другие приложения могут читать буфер обмена. Velin попробует очистить его через 30 секунд.</p>
    </div>
    ${errorArea}`);
}
function connectionPanel() {
  const link = vault.sync;
  const host = link?.mode === 'host';
  const client = link?.mode === 'lan';
  const header = host ? 'Раздача по Wi-Fi' : client ? 'Подключено по Wi-Fi' : link ? 'WebDAV' : 'Синхронизация';
  return `<div class="setting connection">
    <h3>${icon(link && !host && !client ? 'cloud' : 'wifi')} ${header}</h3>
    ${!link ? `
      <p>Используйте доверенную домашнюю сеть. Оба устройства должны быть разблокированы в Velin.</p>
      <div class="link-options">
        <button class="primary" data-act="hostLan">Раздавать по Wi-Fi</button>
        <button class="soft" data-act="connectLan">Подключиться</button>
      </div>
      <button class="link subdued" data-act="connect">${icon('cloud')} Подключить WebDAV</button>` :
      `${host ? `
        <p>На другом устройстве выберите «Подключить по Wi-Fi». Оставьте оба хранилища открытыми в доверенной сети.</p>
        ${link.addresses?.length > 1 ? `<label class="addresses">IP-адрес
          <select id="lan-address">${link.addresses.map(ip => `<option>${escapeText(ip)}</option>`).join('')}</select>
        </label>` : `<div class="addresses">${escapeText(link.url || 'Нет адреса локальной сети')}</div>`}
        ${link.url ? `<button class="soft" data-act="pairCode">${icon('qr')} Показать код</button>` :
          '<p>Подключитесь к домашней сети и нажмите кнопку синхронизации в главном окне.</p>'}
        ${link.devices?.length ? `<h4>Подключённые устройства</h4>
          ${link.devices.map(id => `<div class="device"><span>ID ${escapeText(id.slice(0,8))}</span>
            <button type="button" data-act="revoke" data-device="${escapeText(id)}" class="danger">Отозвать</button></div>`).join('')}` : ''}` :
        `<p>${escapeText(link.url)}</p>
        ${client ? '<p>Оставьте оба хранилища открытыми в одной сети. При смене IP-адреса отключите синхронизацию и подключитесь заново.</p>' : ''}
        ${syncTime ? `<p>${escapeText(syncTime)}</p>` : ''}`}
      ${link.device ? `<small>ID устройства · ${escapeText(link.device.slice(0,8))}</small>` : ''}
      ${syncError ? `<p class="warning">${escapeText(syncError)}</p>` : ''}
      <button class="link subdued" data-act="disconnect">${host ? 'Остановить раздачу' : 'Отключить на устройстве'}</button>`}
    </div>`;
}
let pairTicker;
async function showPairCode() {
  const address = $('#lan-address')?.value;
  modal('Добавить устройство', `<div id="pairing"><p>Получаем код…</p></div>${errorArea}`);
  const area = $('#pairing');
  const pair = await request('pairCode', { address });
  if (!area.isConnected) return;
  area.innerHTML = `
    <p>На другом устройстве отсканируйте QR-код или введите адрес и код вручную. Код одноразовый, не пересылайте его.</p>
    <canvas aria-label="Одноразовый QR-код"></canvas>
    <div class="pair-ip">IP · ${escapeText(pair.address)}</div>
    <strong>${escapeText(pair.code)}</strong>
    <p id="expires"></p>
    <button class="soft" data-act="settings">Закрыть код</button>`;
  const canvas = $('canvas', area);
  const pixels = 8;
  canvas.width = canvas.height = pixels * pair.qr.length;
  const ctx = canvas.getContext('2d');
  ctx.fillStyle = '#fff';
  ctx.fillRect(0, 0, canvas.width, canvas.height);
  ctx.fillStyle = '#000';
  pair.qr.forEach((row, y) => Array.from(row).forEach((cell, x) => {
    if (cell === '1') ctx.fillRect(x * pixels, y * pixels, pixels, pixels);
  }));
  const until = Date.now() + pair.expiresIn * 1000;
  const tick = () => {
    const seconds = Math.max(0, Math.ceil((until - Date.now()) / 1000));
    if (!seconds) {
      settings();
      handleError('Срок действия кода истёк. Запросите новый.');
    } else {
      $('#expires').textContent = 'Код действует ' + Math.floor(seconds / 60) + ':' + String(seconds % 60).padStart(2, '0');
    }
  };
  pairTicker = setInterval(tick, 1000);
  tick();
}
function revoke(id) {
  modal('Отозвать доступ?', `<p>Устройство с ID ${escapeText(id.slice(0,8))} больше не сможет синхронизироваться. Записи на нём сохранятся.</p>
    <form>${errorArea}<div class="actions">
      <button type="button" class="soft" data-act="settings">Отмена</button>
      <button class="primary remove" type="submit">Отозвать</button>
    </div></form>`);
  $('form', dialog).onsubmit = event => {
    event.preventDefault();
    submit(event.target, async () => {
      vault = await request('revoke', { device: id });
      settings();
    });
  };
}
async function hostLan(button) {
  button.disabled = true;
  try {
    vault = await request('hostLan');
    syncError = syncTime = '';
    paintSync();
    if (button.isConnected) settings();
  } finally { button.disabled = false; }
}
function setupLan() {
  modal('Подключиться по Wi-Fi', `<p>${lanHelp}</p>
    <p>Подключить можно только копию этого же хранилища.</p>
    <form autocomplete="off">
      ${lanInputs()}${errorArea}
      <div class="actions">
        <button class="soft" type="button" data-act="settings">Назад</button>
        <button type="submit" class="primary">Подключить</button>
      </div>
    </form>`);
  focusInput('#address');
  $('form', dialog).onsubmit = event => {
    event.preventDefault();
    submit(event.target, async () => {
      vault = await request('connectLan', lanArgs());
      syncError = syncTime = '';
      hideModal();
      updateHome();
      paintSync();
      alertUser('Синхронизация по Wi-Fi включена');
    });
  };
}
function setupCloud() {
  modal('Подключить WebDAV', `<p>Укажите полный HTTPS-адрес нового файла в существующей папке. На других устройствах выберите этот файл при первом запуске.</p>
    <form autocomplete="off">
      ${cloudInputs()}${errorArea}
      <div class="actions">
        <button class="soft" type="button" data-act="settings">Назад</button>
        <button type="submit" class="primary">Подключить</button>
      </div>
    </form>`);
  focusInput('#url');
  $('form', dialog).onsubmit = event => {
    event.preventDefault();
    submit(event.target, async () => {
      vault = await request('connect', cloudArgs());
      syncError = syncTime = '';
      hideModal();
      updateHome();
      paintSync();
      alertUser('WebDAV подключён');
    });
  };
}
function importCsv() {
  modal('Импорт из CSV', `<form id="import">
    <p>Выберите файл с паролями, экспортированный из браузера. Поддерживаются файлы CSV в UTF-8 до 4 МБ.</p>
    <p class="warning">CSV хранит пароли открытым текстом. После проверки импорта удалите файл и его копии.</p>
    <input id="csv-file" type="file" accept=".csv,text/csv" hidden>
    <button type="button" class="soft" id="browse">${icon('download')} Выбрать файл</button>
    <div id="preview"></div>
    ${errorArea}
  </form>`, 'import');
  const form = $('#import');
  const input = $('#csv-file');
  const browse = $('#browse');
  const preview = $('#preview');
  form.onsubmit = event => event.preventDefault();
  browse.onclick = () => input.click();
  input.onchange = async () => {
    const file = input.files[0];
    if (!file) return;
    browse.disabled = true;
    input.value = '';
    preview.replaceChildren();
    $('.error', form).textContent = '';
    try {
      await request('cancelCsv');
      if (!form.isConnected) return;
      if (!file.size || file.size > 4 * 1024 * 1024) return handleError('Выберите непустой CSV-файл до 4 МБ.');
      const csv = await file.text();
      if (!form.isConnected) return;
      if (csv.includes('\uFFFD')) return handleError('Не удалось прочитать CSV. Экспортируйте файл в UTF-8.');
      const result = await request('previewCsv', {csv});
      if (form.isConnected) showRows(form, preview, result);
    } catch (error) {
      if (form.isConnected) handleError(typeof error === 'string' ? error : 'Не удалось прочитать файл.');
    } finally { browse.disabled = false; }
  };
}
function showRows(form, preview, {rows, skipped}) {
  const chosen = new Set();
  const pageSize = 50;
  const duplicates = rows.filter(row => row.duplicate).length;
  let page = 0;
  let filtered = rows;
  preview.innerHTML = `
    <small>Записей · ${rows.length}　Совпадений · ${duplicates}　Пропущено · ${skipped}</small>
    <div class="search">${icon('search')}<input type="search" autocomplete="off" placeholder="Поиск по сервису, логину или сайту" aria-label="Поиск по импорту"></div>
    <label class="sensitive"><input type="checkbox" class="all"> <span>Выбрать все</span></label>
    <div class="scroll rows"></div>
    <div class="pages">${tool('prev', 'back', 'Назад')}<small></small>${tool('next', 'next', 'Далее')}</div>
    <div class="actions">
      <button type="button" class="soft" data-act="dismiss">Отмена</button>
      <button class="primary" type="submit" disabled></button>
    </div>`;
  const list = $('.rows', preview);
  const all = $('.all', preview);
  const submitButton = $('.primary', preview);
  const next = $('[data-act=next]', preview);
  const prev = $('[data-act=prev]', preview);
  function counts() {
    const visible = filtered.filter(row => !row.duplicate);
    const checked = visible.filter(row => chosen.has(row.index)).length;
    all.disabled = !visible.length;
    all.checked = !!checked && checked === visible.length;
    all.indeterminate = !!checked && !all.checked;
    submitButton.textContent = 'Импортировать · ' + chosen.size;
    submitButton.disabled = !chosen.size;
  }
  function draw() {
    const slice = filtered.slice(page * pageSize, (page + 1) * pageSize);
    list.innerHTML = slice.map(row => `
      <label class="csv-row ${row.duplicate ? 'duplicate' : ''}">
        <input type="checkbox" data-row="${Number(row.index)}" ${row.duplicate ? 'disabled' : ''} ${chosen.has(row.index) ? 'checked' : ''}>
        <span class="label"><strong dir="auto">${escapeText(row.name)}</strong>
          <small dir="auto">${escapeText([row.login, row.url].filter(Boolean).join(' · '))}</small></span>
        ${row.duplicate ? '<small>Уже есть</small>' : ''}
      </label>`).join('') || '<p class="empty-search">Нет записей</p>';
    list.scrollTop = 0;
    const pages = Math.ceil(filtered.length / pageSize);
    $('.pages', preview).hidden = pages <= 1;
    $('.pages small', preview).textContent = (page + 1) + ' / ' + pages;
    prev.disabled = page === 0;
    next.disabled = page >= pages - 1;
    counts();
  }
  const search = $('input[type=search]', preview);
  search.oninput = () => {
    const q = search.value.trim().toLowerCase();
    $('.sensitive span', preview).textContent = q ? 'Выбрать найденные' : 'Выбрать все';
    filtered = rows.filter(row => [row.name, row.url, row.login].some(text => String(text || '').toLowerCase().includes(q)));
    page = 0;
    draw();
  };
  search.onkeydown = event => { if (event.key === 'Enter') event.preventDefault(); };
  all.onchange = () => {
    for (const row of filtered) {
      if (row.duplicate) continue;
      if (all.checked) chosen.add(row.index);
      else chosen.delete(row.index);
    }
    draw();
  };
  list.onchange = event => {
    const index = Number(event.target.dataset.row);
    if (event.target.checked) chosen.add(index);
    else chosen.delete(index);
    counts();
  };
  next.onclick = () => { page++; draw(); };
  prev.onclick = () => { page--; draw(); };
  form.onsubmit = event => {
    event.preventDefault();
    if (!chosen.size) return;
    submit(form, async () => {
      vault = await request('importCsv', {indices: [...chosen]});
      hideModal();
      $('#search').value = '';
      updateHome();
      alertUser('Импорт завершён. Проверьте записи и удалите CSV.');
      autoSync();
    });
  };
  draw();
}
function disconnect() {
  const host = vault.sync.mode === 'host';
  modal(host ? 'Остановить раздачу?' : 'Отключить синхронизацию?', `<p>${host ?
    'Другие устройства перестанут получать обновления отсюда. Сохранённые записи останутся на устройствах.' :
    'Синхронизация на этом устройстве остановится. Все записи сохранятся.'}</p>
    <form>${errorArea}
    <div class="actions">
      <button type="button" class="soft" data-act="settings">Назад</button>
      <button type="submit" class="primary">Отключить</button>
    </div></form>`);
  $('form', dialog).onsubmit = event => {
    event.preventDefault();
    submit(event.target, async () => {
      vault = await request('disconnect');
      syncError = syncTime = '';
      hideModal();
      paintSync();
      alertUser('Синхронизация отключена');
    });
  };
}
function shortcut() {
  modal('Быстрая вставка', `
    <p>Нажмите новое сочетание. Используйте Ctrl, Alt${device.os === 'macos' ? ' или Cmd' : ''} и букву, цифру или пробел. Можно добавить Shift.</p>
    <form>
      <div class="recorder keys" tabindex="0">${kbd(device.hotkey)}</div>
      ${errorArea}
      <div class="actions">
        <button class="soft" type="button" data-act="settings">Назад</button>
        <button type="submit" class="primary">Сохранить</button>
      </div>
    </form>`, 'shortcut');
  let chosen = device.hotkey;
  $('.recorder').focus();
  dialog.onkeydown = event => {
    if (!dialog.classList.contains('shortcut') || ['Escape','Tab','Enter'].includes(event.key)) return;
    event.preventDefault();
    event.stopPropagation();
    if (['Alt','Control','Meta','Shift'].includes(event.key)) return;
    const cmd = device.os === 'macos' && event.metaKey;
    if (!(event.ctrlKey || event.altKey || cmd) || !/^(Key[A-Z]|Digit[0-9]|Space)$/.test(event.code))
      return handleError('Нажмите сочетание с буквой, цифрой или пробелом.');
    chosen = [cmd && 'Cmd', event.ctrlKey && 'Ctrl', event.altKey && 'Alt', event.shiftKey && 'Shift',
      event.code.replace(/^(Key|Digit)/, '')].filter(Boolean).join('+');
    $('.recorder').innerHTML = kbd(chosen);
    $('.error', dialog).textContent = '';
  };
  $('form', dialog).onsubmit = event => {
    event.preventDefault();
    submit(event.target, async () => {
      device = await request('hotkey', { hotkey: chosen });
      hideModal();
      updateHome();
      alertUser('Сочетание сохранено');
    });
  };
}


let quickSearch = '';
let inserting = false;
function picker(entry = null) {
  quickEntry = entry;
  cursor = 0;
  app.innerHTML = `<section class="glass picker">
    <header>
      ${entry ? tool('quick-back', 'back', 'К сервисам') + avatar(entry.name)
        + `<div class="label"><h1 dir="auto">${escapeText(displayName(entry))}</h1>${accountSubtitle(entry)}</div>` : logo + '<h1>Быстрая вставка</h1>'}
      ${tool('hide', 'close', 'Закрыть (Esc)')}
    </header>
    ${entry ? '<p>Выберите поле для ввода в предыдущее окно. Проверьте, кому передаёте данные.</p>' : searchBox()}
    <div id="options" class="scroll"></div>
    <footer><span>${kbd('↑+↓')} Выбор</span><span>${kbd('Enter')} ${entry ? 'Вставить' : 'Открыть'}</span><span>${kbd('Esc')} Закрыть</span></footer>
  </section>`;
  if (!entry) {
    $('#search').value = quickSearch;
    $('#search').oninput = () => {
      quickSearch = $('#search').value;
      cursor = 0;
      options();
    };
    focusInput('#search');
  }
  options();
}
function options() {
  const box = $('#options');
  if (quickEntry) {
    box.innerHTML = quickEntry.fields.map((field, index) => `
      <button class="service ${index === cursor ? 'active' : ''}" data-act="insert" data-i="${index}">
        <span class="field-icon">${icon(fieldIcon(field))}</span>
        <strong dir="auto">${escapeText(field.label)}</strong>${icon('next')}
      </button>`).join('');
  } else {
    box.innerHTML = matches().map((item, index) => service(item, index, index === cursor)).join('')
      || (vault.entries.length ? emptySearch() : '<p class="empty-search">Добавьте сервис в главном окне Velin</p>');
  }
}

async function act(button) {
  const index = Number(button.closest('[data-i]')?.dataset.i);
  switch (button.dataset.act) {
    case 'retry': return start();
    case 'join': return auth('join');
    case 'joinLan': return auth('joinLan');
    case 'scanQr': return scanQr(button);
    case 'create': return auth();
    case 'eye': return toggleEye(button);
    case 'hide':
    case 'lock': {
      const mode = button.dataset.act;
      clearSession();
      const state = await request(mode);
      if (state) vault = state;
      return render();
    }
    case 'settings':
      if (syncing) return alertUser('Идёт синхронизация', true);
      return settings();
    case 'sync': return vault.sync ? autoSync(true) : settings();
    case 'hostLan': return hostLan(button);
    case 'connectLan': return setupLan();
    case 'pairCode': return showPairCode();
    case 'revoke': return revoke(button.dataset.device);
    case 'import': return importCsv();
    case 'connect': return setupCloud();
    case 'disconnect': return disconnect();
    case 'shortcut': return shortcut();
    case 'dismiss':
      if (!dialog.querySelector('[aria-busy=true]')) hideModal();
      return;
    case 'add': return editor();
    case 'edit': {
      const id = selected;
      const item = await request('edit', { entry: id, revision: currentEntry().revision });
      if (!dialog.open && selected === id) editor(item);
      return;
    }
    case 'field': {
      const block = addField();
      $('.field-name', block).focus();
      return;
    }
    case 'remove': return button.closest('.edit-field').remove();
    case 'generate': return generate(button);
    case 'select': {
      const entry = matches()[index];
      if (!entry) return;
      if (device.quick) return picker(entry);
      selected = entry.id;
      $$('#services .service').forEach(item => {
        item.classList.toggle('active', item === button);
        item.setAttribute('aria-current', String(item === button));
      });
      $('.panes').classList.add('view-entry');
      return showDetail(entry);
    }
    case 'back': {
      $('.panes').classList.remove('view-entry');
      return showDetail(currentEntry());
    }
    case 'reveal': return reveal(button);
    case 'copy':
      await request('copy', { entry: selected, revision: currentEntry().revision, index });
      return alertUser('Скопировано в буфер обмена');
    case 'quick-back': return picker();
    case 'insert':
      if (inserting || !quickEntry) return;
      inserting = true;
      try {
        await request('insert', { entry: quickEntry.id, revision: quickEntry.revision, index });
      } finally { inserting = false; }
  }
}

document.addEventListener('click', event => {
  const button = event.target.closest('button[data-act]');
  if (button && !button.disabled) act(button).catch(handleError);
});
document.addEventListener('paste', event => {
  if (event.target.matches('input.field-value, #master, #confirm') && /[\r\n]/.test(event.clipboardData?.getData('text/plain') || '')) {
    event.preventDefault();
    handleError('Введите одну строку без переносов.');
  }
});
dialog.addEventListener('cancel', event => {
  event.preventDefault();
  if (!dialog.querySelector('[aria-busy=true]')) hideModal();
});
document.addEventListener('keydown', event => {
  if (!device || dialog.open || event.isComposing || event.defaultPrevented) return;
  if (event.key === 'Escape' && device.quick) {
    event.preventDefault();
    $('[data-act=hide]')?.click();
    return;
  }
  if (!vault.unlocked) return;
  if ((event.ctrlKey || event.metaKey) && event.code === 'KeyK') {
    event.preventDefault();
    $('.panes')?.classList.remove('view-entry');
    $('#search')?.select();
    return;
  }
  if (device.quick) {
    const buttons = $$('#options .service');
    if (event.key === 'Backspace' && quickEntry) {
      event.preventDefault();
      picker();
    } else if (['ArrowDown', 'ArrowUp'].includes(event.key) && buttons.length) {
      event.preventDefault();
      cursor = (cursor + (event.key === 'ArrowDown' ? 1 : -1) + buttons.length) % buttons.length;
      buttons.forEach((button, index) => {
        button.classList.toggle('active', index === cursor);
        button.setAttribute('aria-current', String(index === cursor));
      });
      buttons[cursor].scrollIntoView({block:'nearest'});
      if (event.target.matches('button')) buttons[cursor].focus();
    } else if (event.key === 'Enter' && !event.target.matches('button')) {
      event.preventDefault();
      if (!event.repeat) buttons[cursor]?.click();
    }
  } else {
    if (event.key === 'Escape') {
      if ($('#search').value) {
        $('#search').value = '';
        updateHome();
      } else {
        $('.panes').classList.remove('view-entry');
        showDetail(currentEntry());
      }
    }
    if (!event.target.matches('#search, .service')) return;
    if (event.key === 'Enter' && event.target.id === 'search') {
      $('#services .active')?.click();
    } else if (['ArrowDown', 'ArrowUp'].includes(event.key)) {
      event.preventDefault();
      const buttons = $$('#services .service');
      const index = buttons.findIndex(button => button.classList.contains('active'));
      const next = index + (event.key === 'ArrowDown' ? 1 : -1);
      const button = buttons[(next + buttons.length) % buttons.length];
      button?.click();
      button?.scrollIntoView({block:'nearest'});
      if (event.target.matches('button')) button?.focus();
    }
  }
});

function activity(event) {
  if (!vault.unlocked || !event.isTrusted || Date.now() - touched < 10000) return;
  touched = Date.now();
  request('touch').catch(handleError);
}
['pointerdown', 'keydown', 'wheel'].forEach(name => document.addEventListener(name, activity, {passive: true}));
setInterval(() => { if (vault.sync?.mode === 'host') autoSync(); }, 5000);
setInterval(() => { if (vault.sync?.mode !== 'host') autoSync(); }, 60000);
start();


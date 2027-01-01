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
  image: 'M6 3h12q3 0 3 3v12q0 3-3 3H6q-3 0-3-3V6q0-3 3-3ZM3 17l5-5 4 4 4-5 5 5M15 8h.1',
  add: 'M12 5v14M5 12h14',
  close: 'M6 6l12 12M6 18 18 6',
  back: 'm10 5-7 7 7 7M3 12h18',
  next: 'm9 6 6 6-6 6',
  lock: 'M7 10V7a5 5 0 0 1 10 0v3M6 10h12q2 0 2 2v7q0 2-2 2H6q-2 0-2-2v-7q0-2 2-2ZM12 14v3',
  search: 'M18 10.5a7.5 7.5 0 1 1-15 0 7.5 7.5 0 0 1 15 0ZM16 16l5 5',
  cloud: 'M7.5 19a5.5 5.5 0 0 1-1.6-10.8A7 7 0 0 1 19.5 10 4.65 4.65 0 0 1 18 19Z',
  wifi: 'M2 8q10-9 20 0M5.5 12q6.5-6 13 0M9 16q3-3 6 0M12 20h.01',
  phone: 'M8 2h8q3 0 3 3v14q0 3-3 3H8q-3 0-3-3V5q0-3 3-3ZM10 18h4M10 5h4',
  desktop: 'M5 4h14q3 0 3 3v7q0 2-3 2H5q-3 0-3-2V7q0-3 3-3ZM12 16v4m-5 0h10',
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

// Only a user-selected 48×48 RGBA bitmap can become an account icon. No URLs,
// encoded files, metadata, or markup cross the vault bridge.
const avatarSize = 48;
const avatarLength = avatarSize * avatarSize * 4;
const invalidIcon = 'Выберите изображение PNG, JPEG или WebP до 4 МБ.';
function paintAvatar(parent, encoded) {
  if (typeof encoded !== 'string' || encoded.length !== avatarLength * 4 / 3 ||
      !/^[A-Za-z0-9+/]+$/.test(encoded)) return;
  const bytes = atob(encoded);
  const canvas = document.createElement('canvas');
  canvas.width = canvas.height = avatarSize;
  canvas.className = 'avatar';
  canvas.setAttribute('aria-hidden', 'true');
  const ctx = canvas.getContext('2d');
  if (!ctx) return;
  const pixels = ctx.createImageData(avatarSize, avatarSize);
  for (let i = 0; i < bytes.length; i++) pixels.data[i] = bytes.charCodeAt(i);
  ctx.putImageData(pixels, 0, 0);
  parent.insertBefore(canvas, $('.label', parent) || parent.firstChild);
}

function rasterType(data) {
  const view = new DataView(data);
  const u8 = offset => view.getUint8(offset);
  const u16 = offset => view.getUint16(offset);
  const u32 = offset => view.getUint32(offset);
  const le24 = offset => view.getUint16(offset, true) + (u8(offset + 2) << 16);
  // Bound decoded memory as well as file size before invoking the platform decoder.
  function check(type, w, h) {
    if (!w || !h || w * h > 16777216) throw 'Выберите изображение до 16 мегапикселей.';
    return type;
  }
  if (data.byteLength < 24) throw invalidIcon;
  if (u32(0) === 0x89504e47 && u32(4) === 0x0d0a1a0a && u32(12) === 0x49484452) {
    return check('image/png', u32(16), u32(20));
  }
  if (u16(0) === 0xffd8) {
    // Read the JPEG frame dimensions, skipping APP and other metadata segments.
    let p = 2;
    while (p + 9 < data.byteLength && u8(p) === 0xff) {
      while (p < data.byteLength && u8(p) === 0xff) p++;
      if (p + 8 >= data.byteLength) break;
      const marker = u8(p++);
      const length = u16(p);
      if (length < 2 || p + length > data.byteLength || marker === 0xda) break;
      if (marker >= 0xc0 && marker <= 0xcf && ![0xc4,0xc8,0xcc].includes(marker)) {
        return check('image/jpeg', u16(p + 5), u16(p + 3));
      }
      p += length;
    }
  }
  if (data.byteLength >= 30 && u32(0) === 0x52494646 && u32(8) === 0x57454250) {
    const chunk = u32(12);
    if (chunk === 0x56503858) return check('image/webp', le24(24) + 1, le24(27) + 1);
    if (chunk === 0x5650384c && u8(20) === 0x2f) {
      const dims = view.getUint32(21, true);
      return check('image/webp', 1 + (dims & 0x3fff), 1 + ((dims >>> 14) & 0x3fff));
    }
    if (chunk === 0x56503820 && u8(23) === 0x9d && u16(24) === 0x012a) {
      return check('image/webp', view.getUint16(26, true) & 0x3fff, view.getUint16(28, true) & 0x3fff);
    }
  }
  throw invalidIcon;
}
async function shrinkAvatar(file) {
  if (!file.size || file.size > 4 * 1024 * 1024) throw invalidIcon;
  const data = await file.arrayBuffer();
  const type = rasterType(data);
  if (file.type && file.type !== type) throw invalidIcon;
  const source = await createImageBitmap(new Blob([data], { type }));
  try {
    const canvas = document.createElement('canvas');
    canvas.width = canvas.height = avatarSize;
    const ctx = canvas.getContext('2d');
    ctx.imageSmoothingQuality = 'high';
    const scale = avatarSize / Math.max(source.width, source.height);
    const width = Math.max(1, Math.round(source.width * scale));
    const height = Math.max(1, Math.round(source.height * scale));
    ctx.drawImage(source, Math.floor((avatarSize - width) / 2), Math.floor((avatarSize - height) / 2), width, height);
    const pixels = ctx.getImageData(0, 0, avatarSize, avatarSize).data;
    return btoa(String.fromCharCode(...pixels));
  } finally { source.close(); }
}

function avatarEditor(form, original) {
  const container = $('.avatar-editor', form);
  const input = $('#avatar-file', form);
  const choose = $('[data-act=chooseAvatar]', form);
  const remove = $('[data-act=removeAvatar]', form);
  const save = $('button[type=submit]', form);
  const error = $('.avatar-error', form);
  let current = original || '';
  function preview() {
    $('canvas', container)?.remove();
    if (current) paintAvatar(container, current);
    choose.innerHTML = icon('image') + (current ? 'Заменить иконку' : 'Добавить иконку');
    remove.hidden = !current;
  }
  preview();
  choose.onclick = () => input.click();
  remove.onclick = () => {
    error.textContent = '';
    current = '';
    preview();
  };
  input.onchange = async () => {
    const file = input.files[0];
    if (!file || input.disabled) return;
    input.value = '';
    error.textContent = '';
    input.disabled = choose.disabled = remove.disabled = save.disabled = true;
    choose.textContent = 'Загрузка…';
    try {
      const value = await shrinkAvatar(file);
      if (form.isConnected) current = value;
    } catch (reason) {
      if (form.isConnected) error.textContent = typeof reason === 'string' ? reason : invalidIcon;
    } finally {
      if (form.isConnected) {
        preview();
        input.disabled = choose.disabled = remove.disabled = save.disabled = false;
      }
    }
  };
  return () => input.disabled ? null : current;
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
let deviceLogin = { available: false, enabled: false };
let updates = null;
let updateBusy = false;
let updateError = '';
let autofill = {};
let phoneTimer;
let phoneView = null;
let sizeObserver;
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
    if (message.event === 'filled') return clearSession();
    if (['quick', 'normal', 'locked'].includes(message.event)) start(message.event !== 'locked');
    return;
  }
  const task = pending.get(message.id);
  if (!task) return;
  pending.delete(message.id);
  if (message.ok) task.resolve(message.data);
  else task.reject(message.error || 'Не удалось выполнить действие.');
};

function clearSession() {
  stopPhone();
  sizeObserver?.disconnect();
  session++;
  updateBusy = false;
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

async function start(offerUnlock = false) {
  clearSession();
  try {
    const [platform, state, login] = await Promise.all([
      request('platform'), request('state'), request('deviceStatus').catch(error => {
        if (error === cancelled) throw error;
        return {};
      })
    ]);
    device = platform;
    vault = state;
    deviceLogin = login || {};
    if (device.os === 'android') {
      try { autofill = await request('autofillStatus') || {}; }
      catch (error) {
        if (error === cancelled) return;
        autofill = {};
      }
    }
    render();
    if (device.hotkeyError && !device.quick) alertUser('Сочетание занято. Выберите другое в настройках.', true);
    if (vault.unlocked) autoSync();
    else if (offerUnlock) promptDeviceOnce();
    if (offerUnlock && !device.quick) refreshUpdates();
  } catch (error) {
    if (error !== cancelled) {
      app.innerHTML = `<section class="glass auth"><p>${escapeText(error)}</p>
        <button class="primary" data-act="retry">Повторить</button></section>`;
    }
  }
}

// Only an explicit opening of the app can start a system prompt. In particular,
// returning from the system dialog, re-rendering and locking are not openings.
function promptDeviceOnce() {
  const button = $('#auth [data-act=unlockDevice]');
  if (!button || !deviceLogin.available || deviceLogin.autoUnlock === false) return;
  const opened = performance.now();
  function whenVisible() {
    if (!button.isConnected || button.disabled || $('#master')?.value || performance.now() - opened > 2500) return;
    if (document.hidden || (device.os !== 'android' && !document.hasFocus())) {
      setTimeout(whenVisible, 100);
      return;
    }
    deviceAction(button).catch(handleError);
  }
  requestAnimationFrame(whenVisible);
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
async function dismissModal() {
  if (dialog.matches('[aria-busy=true]') || $('[aria-busy=true]', dialog)) return;
  const optOut = $('#skip-device-offer', dialog);
  if (!optOut?.checked) return hideModal();
  await submit(dialog, async () => {
    await request('dismissDeviceOffer');
    deviceLogin.offerDismissed = true;
    hideModal();
  });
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
function secretInput(id, label, autocomplete = 'new-password', placeholder = '', status = '') {
  const name = label.toLowerCase();
  const caption = `<label for="${id}">${label}</label>`;
  return `<div class="textbox">
    ${status ? `<div class="input-caption">${caption}${status}</div>` : caption}
    <div class="input-row"><input required type="password" id="${id}" placeholder="${escapeText(placeholder)}" autocomplete="${autocomplete}" spellcheck="false" autocapitalize="off">
    ${tool('eye', 'show', 'Показать ' + name, `aria-controls="${id}" data-subject="${escapeText(name)}"`)}</div></div>`;
}
function cloudInputs() {
  return `<label class="textbox">Путь к файлу на WebDAV
    <input required type="url" autocomplete="off" id="url" placeholder="https://dav.example/velin.bin"></label>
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
function resizeWindow(mode) {
  sizeObserver?.disconnect();
  document.body.dataset.mode = mode;
  if (device.os === 'android') return;
  const panel = $('.auth', app);
  const advice = panel && $('#password-advice', panel);
  let lastHeight = -1;
  const fit = () => {
    if (panel && !panel.isConnected) return;
    let measured = panel ? panel.getBoundingClientRect().height : mode === 'main' ? 720 : 480;
    if (advice) {
      // Resize the native window once, rather than recentering it on every frame.
      const current = advice.getBoundingClientRect().height;
      if (advice.hasAttribute('inert') && current > 0) return;
      if (!advice.hasAttribute('inert')) {
        measured += $('.tips-body', advice).getBoundingClientRect().height - current;
      }
    }
    const height = Math.ceil(measured);
    if (lastHeight === height) return;
    lastHeight = height;
    request('resize', { mode, height }).catch(handleError);
  };
  fit();
  if (mode === 'auth' && panel && window.ResizeObserver) {
    sizeObserver = new ResizeObserver(fit);
    sizeObserver.observe(panel);
  }
}

function render() {
  document.body.classList.toggle('compact', device.quick);
  if (!vault.unlocked) return auth();
  if (device.quick) picker();
  else home();
  resizeWindow(device.quick ? 'quick' : 'main');
}

function meter() {
  return `<div class="advice" aria-live="polite">
    <div class="strength"><i></i><i></i><i></i><i></i><span></span></div>
    <small></small>
  </div>`;
}

// An offline hint, never a gate. Avoid precise estimates or sending text elsewhere.
function advise(area, value) {
  const size = Array.from(value).length;
  area.hidden = !size;
  if (!size) return;
  const folded = value.toLowerCase();
  const distinct = new Set(folded).size;
  const sequences = ['0123456789', 'abcdefghijklmnopqrstuvwxyz', 'qwertyuiopasdfghjklzxcvbnm',
    'абвгдеёжзийклмнопрстуфхцчшщъыьэюя', 'йцукенгшщзхъфывапролджэячсмитьбю'];
  const common = /^(?:password|пароль|qwerty|123456|йцукен|admin|letmein)/.test(folded)
    || /^(.{1,64})\1+$/u.test(folded)
    || sequences.some(row => {
      const sample = folded.slice(0, 8);
      return row.repeat(2).includes(sample) || Array.from(row).reverse().join('').repeat(2).includes(sample);
    });
  let score = size < 8 ? 1 : size < 12 ? 2 : size < 16 ? 3 : 4;
  if (distinct < 5 || common) score = 1;
  else if (distinct < 8) score = Math.min(score, 2);
  const rating = $('.strength', area);
  rating.dataset.score = score;
  $('span', rating).textContent = ['', 'Слабый', 'Средний', 'Хороший', 'Сильный'][score];
  $('small', area).textContent = score === 4 ? 'Используйте этот пароль только здесь.'
    : size < 16 ? 'Лучше от 16 символов, без простых повторов.'
    : 'Избегайте повторов и частых сочетаний.';
}

function masterSetup() {
  return `<div class="master-setup">
    ${secretInput('master', 'Мастер-пароль', 'new-password', 'Введите мастер-пароль', '<span id="master-count"></span>')}
    ${secretInput('confirm', 'Подтверждение пароля', 'new-password', 'Повторите пароль', '<span id="match" role="status"></span>')}
  </div>
  <section class="password-tips" aria-labelledby="password-advice-toggle">
    <button type="button" id="password-advice-toggle" aria-expanded="false" aria-controls="password-advice">
      Рекомендации по выбору пароля ${icon('next')}
    </button>
    <div id="password-advice" inert>
      <div class="tips-clip">
        <div class="tips-body">
          <p id="advice-intro">Это только рекомендации. Подойдёт любой непустой пароль, даже если вы пропустите один пункт или все сразу.</p>
          <ul aria-live="polite">
            <li data-state="idle">От 15 символов</li>
            <li data-state="idle">Без повторов вроде «ааа»</li>
            <li data-state="idle">Без сочетаний вроде «1234» или «qwerty»</li>
          </ul>
          <p>Составьте уникальную фразу из случайных слов. Заглавные буквы, цифры и спецсимволы необязательны.</p>
          <div class="guide-links" role="group" aria-label="Источники на английском">
            <button type="button" data-act="passwordGuide" data-guide="owasp" aria-label="OWASP ASVS, раздел 6.2. Открыть в браузере">OWASP ASVS § 6.2</button>
            <button type="button" data-act="passwordGuide" data-guide="itu" aria-label="ITU-T X.1283, раздел 6.3. Открыть PDF в браузере">ITU-T X.1283 § 6.3</button>
          </div>
        </div>
      </div>
    </div>
  </section>
  <div class="master-note" id="master-note">${icon('alert')}
    <p><strong>Сохраните мастер-пароль.</strong> Он нужен для входа на других устройствах. Изменить или восстановить его нельзя.</p>
  </div>`;
}

// Local guidance only. Never send any part of the password to the linked sites.
const characterCount = new Intl.PluralRules('ru');
const characterUnits = { one: 'символ', few: 'символа', many: 'символов', other: 'символов' };
const commonRuns = new Set();
for (const row of ['0123456789', 'abcdefghijklmnopqrstuvwxyz', 'абвгдеёжзийклмнопрстуфхцчшщъыьэюя',
  'qwertyuiop', 'asdfghjkl', 'zxcvbnm', 'йцукенгшщзхъ', 'фывапролджэ', 'ячсмитьбю']) {
  for (let i = 0; i + 4 <= row.length; i++) {
    const run = row.slice(i, i + 4);
    commonRuns.add(run);
    commonRuns.add([...run].reverse().join(''));
  }
}

function updatePasswordAdvice(form) {
  const value = $('#master', form).value;
  const length = Array.from(value).length;
  $('#master-count', form).textContent = length ? length + ' ' + characterUnits[characterCount.select(length)] : '';
  const lower = value.toLowerCase();
  let sequence = false;
  for (let i = 0; i + 4 <= lower.length; i++) {
    if (commonRuns.has(lower.slice(i, i + 4))) {
      sequence = true;
      break;
    }
  }
  const checks = [length >= 15, !/(.)\1\1/u.test(value), !sequence];
  const empty = !value.trim();
  $$('#password-advice li', form).forEach((row, i) => {
    const state = empty ? 'idle' : checks[i] ? 'pass' : 'fail';
    if (row.dataset.state === state) return;
    row.dataset.state = state;
    $('svg', row)?.remove();
    if (!empty) row.insertAdjacentHTML('afterbegin', icon(checks[i] ? 'check' : 'close'));
    const status = { idle: '', pass: ' — выполнено', fail: ' — не выполнено' };
    row.setAttribute('aria-label', row.textContent + status[state]);
  });
}

function comparePasswords(form) {
  const master = $('#master', form);
  const confirm = $('#confirm', form);
  const status = $('#match', form);
  const ready = !!(master.value && confirm.value);
  const same = ready && master.value === confirm.value;
  const state = !ready ? 'empty' : same ? 'same' : 'different';
  if (status.dataset.state !== state) {
    status.dataset.state = state;
    status.innerHTML = !ready ? '' : same ? icon('check') + 'Совпадают' : 'Не совпадают';
  }
  confirm.removeAttribute('aria-invalid');
  $('.error', form).textContent = '';
}

function setupPasswordFields(form, input) {
  const confirm = $('#confirm', form);
  const toggle = $('#password-advice-toggle', form);
  const advice = $('#password-advice', form);
  input.setAttribute('aria-describedby', 'advice-intro master-note');
  confirm.setAttribute('aria-describedby', 'match');
  toggle.onclick = () => {
    const collapsed = advice.toggleAttribute('inert');
    toggle.setAttribute('aria-expanded', String(!collapsed));
  };
  input.oninput = () => {
    input.removeAttribute('aria-invalid');
    updatePasswordAdvice(form);
    comparePasswords(form);
  };
  confirm.oninput = () => comparePasswords(form);
}

function auth(join = '') {
  stopPhone();
  const creating = !vault.exists && !join;
  const lan = join === 'joinLan';
  const android = device.os === 'android';
  const quickUnlock = vault.exists && deviceLogin.enabled;
  const token = vault.exists && !android && deviceLogin.tokenEnabled;
  const phone = vault.exists && !android && vault.phone;
  const preferred = quickUnlock ? 'unlockDevice' : token ? 'unlockToken' : phone ? 'beginPhone' : '';
  const title = creating ? 'Создайте хранилище' : lan ? 'Подключение по Wi-Fi' : join ? 'Подключить WebDAV' : 'Хранилище закрыто';
  app.innerHTML = `<section class="auth${creating ? ' setup' : ''}">
    ${device.quick ? tool('hide', 'close', 'Закрыть') : ''}
    <h1>${title}</h1>
    ${join ? `<p>${lan ? lanHelp : 'Укажите адрес существующего файла и введите его мастер-пароль.'}</p>` : ''}
    <form id="auth" autocomplete="off">
      ${quickUnlock ? `<button class="primary" type="button" data-act="unlockDevice">${icon('shield')} ${deviceName()}</button>` : ''}
      ${token ? `<button class="${preferred === 'unlockToken' ? 'primary' : 'soft'}" type="button" data-act="unlockToken">${icon('key')} Войти с YubiKey</button>` : ''}
      ${phone ? `<button class="${preferred === 'beginPhone' ? 'primary' : 'soft'}" type="button" data-act="beginPhone">${icon('qr')} Войти с телефона</button>` : ''}
      ${lan && android ? `<button class="soft" type="button" data-act="scanQr">${icon('qr')} Сканировать QR-код</button>` : ''}
      ${lan ? lanInputs() : join ? cloudInputs() : ''}
      ${creating ? masterSetup() : secretInput('master', 'Мастер-пароль', 'off')}
      ${errorArea}
      <button class="${preferred ? 'soft' : 'primary'}" type="submit">${icon(creating ? 'vault' : join ? 'sync' : 'lock')} ${creating ? 'Создать хранилище' : join ? 'Подключить' : 'Открыть'}</button>
    </form>
    ${vault.exists ? ''
      : join ? `<button class="link" data-act="create">${icon('back')} Создать новое</button>` :
      `<div class="open-existing" role="group" aria-labelledby="existing-title">
        <div id="existing-title">Уже есть хранилище?</div>
        <button class="soft" data-act="joinLan" aria-label="Подключить по Wi-Fi">${icon('wifi')} По Wi-Fi</button>
        <button class="soft" data-act="join" aria-label="Открыть файл на WebDAV">${icon('cloud')} VPS / WebDAV</button>
      </div>`}
    </section>`;
  const form = $('#auth');
  const input = $('#master');
  if (creating) setupPasswordFields(form, input);
  focusInput(preferred ? '[data-act=' + preferred + ']' : lan ? '#address' : join ? '#url' : '#master');
  resizeWindow('auth');
  form.onsubmit = event => {
    event.preventDefault();
    const master = input.value;
    if (creating) {
      if (!master.trim()) {
        input.setAttribute('aria-invalid', 'true');
        input.focus();
        return handleError('Введите мастер-пароль. Одних пробелов недостаточно.');
      }
      const confirm = $('#confirm', form);
      if (master !== confirm.value) {
        confirm.setAttribute('aria-invalid', 'true');
        confirm.focus();
        return handleError('Исправьте подтверждение пароля.');
      }
    }
    const args = lan ? { ...lanArgs(), master } : join ? { ...cloudArgs(), master } : { master };
    for (const field of $$('.input-row input[type=text]', form)) {
      toggleEye($('[data-act=eye]', field.closest('.input-row')));
    }
    submit(form, async () => {
      vault = await request(creating ? 'create' : join || 'unlock', args);
      render();
      if (!creating && !join) autoSync();
      if (android && vault.unlocked && deviceLogin.available && !deviceLogin.enabled && !deviceLogin.offerDismissed) {
        offerDeviceUnlock();
      }
    });
  };
}

async function submit(form, action) {
  if (form.getAttribute('aria-busy') === 'true') return;
  form.setAttribute('aria-busy', 'true');
  const controls = $$('button:enabled, input:enabled, textarea:enabled, select:enabled', form.closest('section.auth') || form);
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
  const verb = hidden ? 'Скрыть' : 'Показать';
  button.title = button.dataset.subject ? verb + ' ' + button.dataset.subject : verb;
  button.setAttribute('aria-label', button.title);
}

function searchBox() {
  return `<div class="search">${icon('search')}<input type="search" id="search" aria-label="Поиск сервиса или аккаунта" placeholder="Сервис или аккаунт" autocomplete="off"></div>`;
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
function fieldIcon(field) {
  if (/email|e-mail|почт/i.test(field.label)) return 'mail';
  if (/код|code|pin/i.test(field.label)) return 'shield';
  if (/login|логин|user|имя/i.test(field.label)) return 'user';
  return field.secret ? 'key' : 'field';
}
function service(item, index, active) {
  return `<button class="service ${active ? 'active' : ''}" data-act="select" data-i="${index}" aria-current="${!!active}">
    <span class="label"><strong dir="auto">${escapeText(displayName(item))}</strong>
    ${accountSubtitle(item)}</span></button>`;
}
function drawServiceIcons(box, items) {
  items.forEach((entry, index) => {
    if (entry.avatar) paintAvatar(box.children[index], entry.avatar);
  });
}
function emptySearch() {
  return `<p class="empty-search">Сервисов с таким названием нет</p>`;
}

function home() {
  app.innerHTML = `<div id="home">
    <header class="bar">
      <button id="sync" data-act="sync"></button>
      <button id="update-ready" data-act="updates" hidden>Обновить</button>
      ${tool('settings','settings','Настройки')}
      ${tool('lock','lock','Заблокировать')}
    </header>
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
  paintUpdates();
  $('#search').oninput = () => updateHome();
  updateHome();
}

function updateHome() {
  const first = !vault.entries.length;
  $('.panes').classList.toggle('first-run', first);
  if (first) $('#search').value = '';
  const items = matches();
  $('#total').textContent = vault.entries.length;
  const current = items.find(item => item.id === selected);
  const entry = current || items[0];
  selected = entry?.id ?? null;
  $('#services').innerHTML = items.map((item, index) => service(item, index, item.id === selected)).join('')
    || (first ? '' : emptySearch());
  drawServiceIcons($('#services'), items);
  showDetail(entry);
}

function showDetail(entry, animate = false) {
  const pane = $('#detail');
  pane.classList.toggle('selected-entry', animate);
  pane.classList.toggle('placeholder', !entry);
  if (!entry) {
    $('.panes').classList.remove('view-entry');
    pane.innerHTML = vault.entries.length
      ? `<div class="empty"><span>${icon('search')}</span>
          <h2>Нет совпадений</h2>
          <button class="soft" data-act="resetSearch">Сбросить поиск</button></div>`
      : `<div class="empty"><span>${icon('vault')}</span>
          <h1>Ваше хранилище</h1>
          <p>Сохраните логин, пароль и коды восстановления в одной записи.</p>
          <button class="primary" data-act="add">${icon('add')} Добавить сервис</button></div>`;
    return;
  }
  pane.innerHTML = `
    <header class="detail-title">${tool('back','back','К списку')}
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
    </div>`;
  paintAvatar($('.detail-title', pane), entry.avatar);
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
    </div>${meter()}`;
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
  block.grade = () => {
    const name = $('.field-name', block).value;
    advise($('.advice', block), /парол|password|passphrase|^pwd$/i.test(name) ? block.readValue() : '');
  };
  block.oninput = block.grade;
  block.grade();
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
  row.parentElement.grade();
}

function editor(item = null) {
  modal(item ? 'Изменить сервис' : 'Новый сервис',
    `<form id="edit" autocomplete="off">
      <div class="entry-head">
        <label class="textbox">Название сервиса
          <input id="name" required maxlength="128" autocomplete="off">
        </label>
        <label class="textbox">
          <span>Подпись аккаунта <span class="optional">(необязательно)</span></span>
          <input id="account" maxlength="128" autocomplete="off">
        </label>
      </div>
      <div>
        <div class="avatar-editor">
          <input type="file" id="avatar-file" accept="image/png,image/jpeg,image/webp" hidden>
          <button type="button" class="link" data-act="chooseAvatar"></button>
          ${tool('removeAvatar','trash','Убрать иконку')}
        </div>
        <div class="avatar-error" role="alert"></div>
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
  const readAvatar = avatarEditor($('#edit'), item?.avatar);
  const defaults = [{ label: 'Email', secret: false }, { label: 'Пароль', secret: true }];
  (item?.fields || defaults).forEach(addField);
  focusInput('#name');
  $('#edit').onsubmit = event => {
    event.preventDefault();
    const name = $('#name').value.trim();
    const account = $('#account').value.trim();
    const avatar = readAvatar();
    if (avatar === null) return;
    const fields = $$('.edit-field').map(block => ({
      label: $('.field-name', block).value.trim(),
      value: block.readValue(),
      secret: $('input[type=checkbox]', block).checked
    }));
    if (!name || !fields.length || fields.some(f => !f.label)) return handleError('Укажите название сервиса и хотя бы одно поле с названием.');
    if (fields.some(f => !f.value)) return handleError('Заполните или удалите пустые поля.');
    submit(event.target, async () => {
      const known = new Set(vault.entries.map(e => e.id));
      vault = await request('save', { entry: item?.id ?? null, revision: item?.revision, name, account, avatar, fields });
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

const idleOptions = [[1,'1 минута'],[5,'5 минут'],[15,'15 минут'],[30,'30 минут'],[60,'1 час'],[240,'4 часа'],[480,'8 часов']];

async function refreshUpdates(cmd = 'updateStatus', args = {}) {
  if (updateBusy) return;
  const active = session;
  updateBusy = cmd;
  updateError = '';
  paintUpdates();
  try {
    const result = await request(cmd, args);
    if (active === session) updates = result;
  } catch (error) {
    if (error !== cancelled && active === session) updateError = String(error);
  } finally {
    if (active === session) {
      updateBusy = false;
      paintUpdates();
    }
  }
}

function paintUpdates() {
  const badge = $('#update-ready');
  if (badge) badge.hidden = !updates?.ready;
  const panel = $('#updates');
  if (!panel) return;
  const ready = updates?.ready;
  const auto = $('#auto-update', panel);
  if (updateBusy !== 'setAutoUpdate') auto.checked = !!updates?.automatic;
  auto.disabled = updateBusy || !updates;
  $('#installed-version',panel).textContent = updates?.version ? 'Текущая версия ' + updates.version : '';
  $('#update-message',panel).textContent = updateBusy === 'setAutoUpdate' ? 'Сохраняем настройку…' :
    updateBusy ? 'Проверяем обновления…' :
    ready ? 'Версия ' + ready + ' готова к установке' :
    updates?.failed ? 'Не удалось проверить обновления.' :
    updates?.checked ? 'Последняя проверка ' + new Date(updates.checked * 1000).toLocaleString('ru', {
      day:'numeric', month:'long', hour:'2-digit', minute:'2-digit'
    }) : 'Обновления ещё не проверялись.';
  $('.error',panel).textContent = updateError;
  const install = $('[data-act=installUpdate]', panel);
  install.hidden = !ready;
  install.disabled = updateBusy;
  $('[data-act=checkUpdate]',panel).disabled = updateBusy;
  $('#update-hint',panel).hidden = !ready;
}

function updateSettings() {
  const mac = device.os === 'macos';
  const android = device.os === 'android';
  modal('Обновления', `
    <div id="updates">
      <p id="installed-version"></p>
      <label><input id="auto-update" type="checkbox">Автообновление</label>
      <p>Проверять GitHub каждые 12 часов при работе приложения и скачивать подписанные обновления. Установка только с вашего согласия.</p>
      <div id="update-message" role="status"></div>
      <p id="update-hint" hidden>${android ? 'Подтвердите установку в Android. Если система запросит разрешение, вернитесь сюда после его выдачи и нажмите «Установить» ещё раз.' :
        mac ? 'Приложение закроется. Перетащите Velin из образа в «Программы» и подтвердите замену.' :
        'Приложение закроется и запустится снова после установки.'}</p>
      ${errorArea}
      <button class="primary" data-act="installUpdate" hidden>${android ? 'Установить' : mac ? 'Открыть DMG и выйти' : 'Установить и перезапустить'}</button>
      <button class="soft" data-act="checkUpdate">Проверить обновления</button>
      <button class="link" data-act="settings">Назад</button>
    </div>`);
  $('#auto-update').onchange = event => refreshUpdates('setAutoUpdate', {enabled:event.target.checked});
  paintUpdates();
  if (!updates && !updateBusy) refreshUpdates();
}

function settings() {
  const android = device.os === 'android';
  const protection = `<div class="setting protection">
    ${android ? deviceSettings() : `<h3>${icon('shield')} Защита</h3>
      <p>Открывайте хранилище без повторного ввода мастер-пароля.</p>
      <button class="soft methods" data-act="methods">${icon('key')} Способы входа</button>`}
    <label class="choice">Автоблокировка
      <span class="dropdown"><select id="idle" aria-label="Автоблокировка при бездействии">${idleOptions.map(([n, label]) =>
        `<option value="${n}" ${n === (vault.idleMinutes ?? 5) ? 'selected' : ''}>${label}</option>`).join('')}</select></span>
    </label>
    <p class="idle-hint">${android ? 'При выходе из приложения хранилище блокируется.' :
      'Если закрыть окно или заблокировать экран, вход потребуется сразу.'}</p>
  </div>`;
  const actions = `<div class="setting setting-actions">
    ${android ? '' : `<h3>${icon('field')} Перенос данных</h3>`}
    ${android && autofill.available ? `<button class="soft" data-act="autofill">${icon('keyboard')} ${autofill.enabled ? 'Автозаполнение включено' : 'Автозаполнение Android'}</button>` : ''}
    <button class="soft" data-act="import">${icon('download')} Импорт паролей из CSV</button>
  </div>`;
  modal('Настройки', `
    <div class="settings-grid">
      ${android ? protection + actions + connectionPanel() : `
        ${connectionPanel()}${protection}${actions}
        <div class="setting">
          <h3>${icon('keyboard')} Быстрая вставка</h3>
          <button class="soft keys" data-act="shortcut">${icon('edit')} ${kbd(device.hotkey)}</button>
          ${device.hotkeyError ? '<p class="warning">Сочетание занято. Выберите другое.</p>' : ''}
        </div>`}
    </div>
    ${errorArea}`, android ? '' : 'settings');
  $('#modal-title').insertAdjacentHTML('afterend',
    '<button class="link update-link" data-act="updates">Обновления</button>');
  $('#idle').onchange = async event => {
    const field = event.target;
    const minutes = Number(field.value);
    field.disabled = true;
    try {
      const saved = await request('setIdle', {minutes});
      vault.idleMinutes = saved.idleMinutes;
      alertUser('Время блокировки изменено');
    } catch (error) {
      field.value = vault.idleMinutes ?? 5;
      handleError(error);
    } finally { field.disabled = false; }
  };
}
function connectionPanel() {
  const link = vault.sync;
  const host = link?.mode === 'host';
  const client = link?.mode === 'lan';
  const header = host ? 'Раздача по Wi-Fi' : client ? 'Подключено по Wi-Fi' : link ? 'WebDAV' : 'Синхронизация';
  return `<div class="setting connection">
    <h3>${icon(!link ? 'sync' : host || client ? 'wifi' : 'cloud')} ${header}</h3>
    ${!link ? `
      <p>Хранилище на этом устройстве. Подключите другие устройства по Wi-Fi или через сервер.</p>
      <div class="link-options">
        <button class="soft" data-act="hostLan">${icon('wifi')} Раздавать по Wi-Fi</button>
        <button class="soft" data-act="connectLan">${icon('qr')} Подключиться по коду</button>
        <button class="soft" data-act="connect">${icon('cloud')} Свой VPS или WebDAV</button>
      </div>` :
      `${host ? `
        <p>В той же сети откройте «По Wi-Fi» на другом устройстве и введите код.</p>
        ${link.addresses?.length > 1 ? `<label class="addresses">IP-адрес
          <span class="dropdown"><select id="lan-address">${link.addresses.map(ip => `<option>${escapeText(ip)}</option>`).join('')}</select></span>
        </label>` : `<div class="addresses">${escapeText(link.url || 'Нет адреса локальной сети')}</div>`}
        ${link.url ? `<button class="soft" data-act="pairCode">${icon('qr')} Показать код</button>` :
          '<p>Подключитесь к домашней сети и нажмите кнопку синхронизации в главном окне.</p>'}
        ${link.devices?.length ? `<h4>Подключённые устройства</h4>
          ${link.devices.map(id => `<div class="device"><span>ID ${escapeText(id.slice(0,8))}</span>
            ${device.os === 'android' ? '' : `<button class="link" data-act="${vault.phoneId === id ? 'disablePhone' : 'enablePhone'}" data-device="${escapeText(id)}">
              ${icon('phone')} ${vault.phoneId === id ? 'Отключить вход' : 'Вход с телефона'}</button>`}
            <button type="button" data-act="revoke" data-device="${escapeText(id)}" class="danger">Отозвать</button></div>`).join('')}` : ''}` :
        `<p>${escapeText(link.url)}</p>
        ${client ? '<p>Оставьте оба хранилища открытыми в одной сети. При смене IP-адреса отключите синхронизацию и подключитесь заново.</p>' : ''}
        ${syncTime ? `<p>${escapeText(syncTime)}</p>` : ''}`}
      ${link.device ? `<small>ID устройства · ${escapeText(link.device.slice(0,8))}</small>` : ''}
      ${syncError ? `<p class="warning">${escapeText(syncError)}</p>` : ''}
      <button class="link subdued" data-act="disconnect">${host ? 'Остановить раздачу' : 'Отключить на устройстве'}</button>`}
    </div>`;
}
function offerDeviceUnlock() {
  modal('Быстрый вход', `
    <p>Открывать хранилище по отпечатку пальца или коду экрана?</p>
    <p>Войти сможет любой, кто знает код экрана.</p>
    <label><input id="skip-device-offer" type="checkbox">Больше не предлагать</label>
    ${errorArea}
    <div class="actions">
      <button class="soft" data-act="dismiss">Позже</button>
      <button class="primary" data-act="enableDevice">Включить</button>
    </div>`, 'device-offer');
  $('#skip-device-offer').onchange = event => {
    $('.actions .soft', dialog).textContent = event.target.checked ? 'Закрыть' : 'Позже';
  };
}

function deviceSettings() {
  const { available, enabled } = deviceLogin;
  const linked = vault.sync?.mode === 'lan';
  return `<h3>${icon('shield')} Отпечаток или код экрана</h3>
    ${available || enabled ? `
      <p>${enabled ? 'Вход на этом телефоне включён.' :
        'Любой, кто пройдёт проверку Android на этом телефоне, получит доступ к записям.'}</p>
      <button class="soft" data-act="${enabled ? 'disableDevice' : 'enableDevice'}">
        ${icon('shield')} ${enabled ? 'Отключить быстрый вход' : 'Включить быстрый вход'}
      </button>
      ${linked && enabled ? `<p class="approve-note">Сканируйте код входа только со своего компьютера. Сначала разрешите вход для этого телефона в настройках компьютера.</p>
        <button class="soft" data-act="approveDesktop">${icon('qr')} Подтвердить вход на компьютере</button>` : ''}` :
      '<p>Для быстрого входа нужна блокировка экрана на Android 11 или новее.</p>'}`;
}

function deviceName() {
  return device.os === 'android' ? 'Отпечаток или код экрана' : device.os === 'macos' ? 'Touch ID' : 'Windows Hello';
}

function unlockMethods() {
  const { available, enabled, tokenAvailable, tokenEnabled, persistent } = deviceLogin;
  const name = deviceName();
  const system = device.os === 'macos' ? 'Подтверждайте вход отпечатком пальца.' : 'Вход по лицу, отпечатку пальца или PIN Windows.';
  modal('Способы входа', `
    <p>Мастер-пароль остаётся доступен. Дополнительные способы действуют только на этом компьютере.</p>
    <div class="setting">
      <h3>${icon('shield')} ${name}</h3>
      <p>${available ? system : `Проверка ${name} недоступна на этом устройстве.`}
        ${persistent === false && available ? 'Быстрый вход действует до выхода из программы.' : ''}</p>
      ${available || enabled ? `<button class="soft" data-act="${enabled ? 'disableDevice' : 'enableDevice'}">${enabled ? 'Отключить' : 'Включить'} ${name}</button>` : ''}
    </div>
    <div class="setting">
      <h3>${icon('key')} YubiKey</h3>
      <p>${tokenAvailable ? 'Нужен слот с настроенным Challenge-Response. Рекомендуем подтверждение касанием.' : 'Для входа нужен YubiKey Manager CLI (ykman).'}</p>
      ${tokenAvailable || tokenEnabled ? `<button class="soft" data-act="${tokenEnabled ? 'disableToken' : 'enableToken'}">${tokenEnabled ? 'Отключить YubiKey' : 'Подключить YubiKey'}</button>` : ''}
    </div>
    <div class="setting">
      <h3>${icon('phone')} Вход с телефона</h3>
      <p>${vault.phone ? 'Разрешён для привязанного телефона.' : 'Подключите телефон по Wi-Fi и разрешите вход в списке устройств.'}</p>
    </div>
    ${errorArea}
    <button class="link return" data-act="settings">${icon('back')} Назад</button>`);
}

function enroll(action) {
  const token = action === 'enableToken';
  modal(token ? 'Подключить YubiKey' : deviceName(), `
    <p>${token ? 'Подключите один YubiKey с настроенным слотом HMAC-SHA1. Коснитесь ключа, когда он замигает. Содержимое слота не изменится.' :
      'Подтвердите мастер-пароль, затем пройдите системную проверку.'}</p>
    <p class="warning">${token ? 'Человек с этим ключом и доступом к компьютеру сможет открыть хранилище.' :
      'Любой, кто пройдёт эту системную проверку на компьютере, сможет открыть хранилище.'}</p>
    <form id="enroll" autocomplete="off">
      ${token ? '<label class="choice">Слот YubiKey<span class="dropdown"><select id="token-slot"><option value="1">1</option><option value="2" selected>2</option></select></span></label>' : ''}
      ${secretInput('enroll-master','Мастер-пароль','off')}
      ${errorArea}
      <div class="actions">
        <button type="button" class="soft" data-act="methods">Назад</button>
        <button type="submit" class="primary">Подтвердить</button>
      </div>
    </form>`);
  const form = $('#enroll');
  focusInput('#enroll-master');
  form.onsubmit = event => {
    event.preventDefault();
    submit(form, async () => {
      const input = $('#enroll-master');
      const args = {master:input.value};
      if (token) args.slot = Number($('#token-slot').value);
      input.value = '';
      const result = request(action, args);
      args.master = '';
      await result;
      deviceLogin = await request('deviceStatus');
      if (form.isConnected) unlockMethods();
    });
  };
}

function autofillSettings() {
  modal('Автозаполнение Android', `
    <p>${autofill.enabled ? 'Velin уже выбран в Android.' : 'Выберите Velin в настройках автозаполнения Android.'}</p>
    <p>В поле входа нажмите Velin над клавиатурой или в системном меню. Проверьте получателя, откройте хранилище и выберите нужное поле.</p>
    ${errorArea}
    <div class="actions">
      <button class="soft" data-act="settings">Назад</button>
      ${autofill.enabled ? '' : '<button class="primary" data-act="enableAutofill">Выбрать в Android</button>'}
    </div>`);
}

async function deviceAction(button) {
  const action = button.dataset.act;
  if (action === 'unlockDevice' || action === 'unlockToken') {
    return submit($('#auth'), async () => {
      vault = await request(action);
      render();
      autoSync();
    });
  }
  if (device.os !== 'android' && action.startsWith('enable')) return enroll(action);
  const controls = $$('button:enabled, input:enabled', dialog);
  dialog.setAttribute('aria-busy', 'true');
  controls.forEach(node => { node.disabled = true; });
  try {
    await request(action);
    if (action === 'approveDesktop') {
      hideModal();
      alertUser('Вход на компьютере подтверждён');
    } else {
      deviceLogin = await request('deviceStatus');
      if (!button.isConnected) return;
      if (dialog.classList.contains('device-offer')) {
        if (!deviceLogin.enabled) return handleError('Не удалось включить быстрый вход.');
        hideModal();
        alertUser('Быстрый вход включён');
      } else if (device.os === 'android') settings();
      else unlockMethods();
    }
  } finally {
    dialog.removeAttribute('aria-busy');
    controls.forEach(node => { node.disabled = false; });
  }
}

function phonePermission(id, enable) {
  modal(enable ? 'Разрешить вход с телефона?' : 'Отключить вход с телефона?', `
    <p>${enable ? `Сверьте ID телефона <strong>${escapeText(id.slice(0,8))}</strong> в его настройках Velin.
      После включения тот, кто сможет разблокировать Velin на этом телефоне и пройти проверку Android, сможет открыть хранилище на компьютере по QR-коду.
      ${vault.phoneId ? 'Прежний телефон потеряет это разрешение.' : ''}` :
      'Мастер-пароль и синхронизация по Wi-Fi продолжат работать.'}</p>
    <form>${errorArea}<div class="actions">
      <button type="button" class="soft" data-act="settings">Отмена</button>
      <button class="primary" type="submit">${enable ? 'Разрешить' : 'Отключить'}</button>
    </div></form>`);
  $('form', dialog).onsubmit = event => {
    event.preventDefault();
    submit(event.target, async () => {
      vault = await request(enable ? 'enablePhone' : 'disablePhone', enable ? { device: id } : {});
      settings();
    });
  };
}

function stopPhone() {
  if (!phoneView) return;
  clearTimeout(phoneTimer);
  phoneView = null;
  request('cancelPhone').catch(() => {});
}

async function beginPhone(address) {
  stopPhone();
  app.innerHTML = `<section class="auth phone">
    ${device.quick ? tool('hide', 'close', 'Закрыть') : ''}
    <h1>Вход с телефона</h1>
    <p>Откройте настройки Velin на привязанном телефоне в той же сети. Выберите «Подтвердить вход на компьютере» и отсканируйте код.</p>
    <div id="phone-code">Получаем код…</div>
    ${errorArea}
    <button class="soft join" data-act="cancelPhone">${icon('back')} Ввести мастер-пароль</button>
  </section>`;
  const target = phoneView = $('#phone-code');
  resizeWindow('auth');
  function fail(error) {
    if (target !== phoneView || error === cancelled) return;
    stopPhone();
    target.innerHTML = `<button class="link" data-act="beginPhone">${icon('sync')} Получить новый код</button>`;
    handleError(error);
  }
  try {
    const challenge = await request('beginPhone', {address});
    if (target !== phoneView) return;
    target.innerHTML = `<canvas aria-label="QR-код для входа"></canvas>
      ${challenge.addresses?.length > 1 ? `<label class="addresses">IP-адрес
        <span class="dropdown"><select>${challenge.addresses.map(ip => `<option>${escapeText(ip)}</option>`).join('')}</select></span>
      </label>` : ''}
      <small></small>`;
    const selector = $('select', target);
    if (selector) {
      selector.value = challenge.address;
      selector.onchange = () => beginPhone(selector.value);
    }
    drawQr($('canvas', target), challenge.qr);
    const until = Date.now() + challenge.remaining * 1000;
    const poll = async () => {
      if (target !== phoneView) return;
      try {
        const remaining = Math.ceil((until - Date.now()) / 1000);
        $('small',target).textContent = 'Код действует ещё ' + Math.max(0, remaining) + ' с';
        const next = await request('pollPhone');
        if (target !== phoneView) {
          // A confirmation can arrive while the user is cancelling the challenge.
          if (next?.unlocked) await request('lock');
          return;
        }
        if (next?.unlocked) {
          phoneView = null;
          vault = next;
          render();
          autoSync();
        } else if (remaining <= 0) fail('Срок действия кода истёк.');
        else phoneTimer = setTimeout(poll, 500);
      } catch (error) { fail(error); }
    };
    poll();
  } catch (error) { fail(error); }
}

function drawQr(canvas, matrix) {
  const pixels = 8;
  canvas.width = canvas.height = pixels * matrix.length;
  const ctx = canvas.getContext('2d');
  ctx.fillStyle = '#fff';
  ctx.fillRect(0, 0, canvas.width, canvas.height);
  ctx.fillStyle = '#000';
  matrix.forEach((row, y) => Array.from(row).forEach((cell, x) => {
    if (cell === '1') ctx.fillRect(x * pixels, y * pixels, pixels, pixels);
  }));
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
  drawQr($('canvas', area), pair.qr);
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
  modal('Свой VPS или WebDAV', `<p>Укажите HTTPS-адрес файла, например https://vault.example.org/velin.bin. На сервер отправляется зашифрованная копия. Для входа используйте отдельный пароль сервера.</p>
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
    <small class="import-counts"><span>Записей · ${rows.length}</span><span>Совпадений · ${duplicates}</span><span>Пропущено · ${skipped}</span></small>
    <div class="search">${icon('search')}<input type="search" autocomplete="off" placeholder="Сервис, логин или сайт" aria-label="Поиск по импорту"></div>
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
  app.innerHTML = `<section class="picker${entry ? ' picking-field' : ''}">
    <header>
      ${entry ? tool('quick-back', 'back', 'К сервисам')
        + `<div class="label"><h1 dir="auto">${escapeText(displayName(entry))}</h1>${accountSubtitle(entry)}</div>` : '<h1>Быстрая вставка</h1>'}
      ${tool('hide', 'close', 'Закрыть')}
    </header>
    ${entry ? '<p>Проверьте, кому передаёте данные.</p>' : searchBox()}
    <div id="options" class="scroll"></div>
  </section>`;
  if (entry) paintAvatar($('.picker header'), entry.avatar);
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
    const items = matches();
    box.innerHTML = items.map((item, index) => service(item, index, index === cursor)).join('')
      || (vault.entries.length ? emptySearch() : '<p class="empty-search">Добавьте сервис в главном окне Velin</p>');
    drawServiceIcons(box, items);
  }
}

async function act(button) {
  const index = Number(button.closest('[data-i]')?.dataset.i);
  switch (button.dataset.act) {
    case 'resetSearch':
      $('#search').value = '';
      updateHome();
      return focusInput('#search');
    case 'retry': return start();
    case 'updates': return updateSettings();
    case 'checkUpdate': return refreshUpdates('checkUpdate');
    case 'installUpdate': {
      if (!updates?.ready || updateBusy || !vault.unlocked) return;
      return submit(dialog, () => request('installUpdate', {version: updates.ready}));
    }
    case 'join': return auth('join');
    case 'joinLan': return auth('joinLan');
    case 'scanQr': return scanQr(button);
    case 'create': return auth();
    case 'passwordGuide': return request('passwordGuide', { guide: button.dataset.guide });
    case 'methods': return unlockMethods();
    case 'autofill': return autofillSettings();
    case 'enableAutofill': return request('enableAutofill');
    case 'enableToken':
    case 'disableToken':
    case 'unlockToken':
    case 'enableDevice':
    case 'disableDevice':
    case 'unlockDevice':
    case 'approveDesktop': return deviceAction(button);
    case 'enablePhone':
    case 'disablePhone': return phonePermission(button.dataset.device, button.dataset.act === 'enablePhone');
    case 'beginPhone': return beginPhone();
    case 'cancelPhone': return auth();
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
    case 'dismiss': return dismissModal();
    case 'add': return editor();
    case 'edit': {
      const id = selected;
      const item = await request('edit', { entry: id, revision: currentEntry().revision });
      if (!dialog.open && selected === id) editor(item);
      return;
    }
    case 'field': {
      const block = addField();
      block.classList.add('new-field');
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
      return showDetail(entry, true);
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
  dismissModal().catch(handleError);
});
document.addEventListener('keydown', event => {
  if (!device || dialog.open || event.isComposing || event.defaultPrevented) return;
  if (event.key === 'Escape' && device.quick) {
    event.preventDefault();
    $('[data-act=hide]')?.click();
    return;
  }
  if (event.key === 'Escape' && $('#phone-code')) {
    event.preventDefault();
    return auth();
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
setInterval(() => {
  if (!document.hidden && vault.unlocked && !device.quick && updates?.automatic) refreshUpdates();
}, 30 * 60 * 1000);
start(true);


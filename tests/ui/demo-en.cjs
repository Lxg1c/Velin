// Runs only in the local Playwright demo. Keep translated text out of the
// application, its IPC messages and the shared test fixture.
module.exports = function translateDemo() {
 const labels = {
   'Создайте хранилище':'Create vault',
   'Создать хранилище':'Create vault',
   'Мастер-пароль':'Master password',
   'Введите мастер-пароль':'Enter your master password',
   'Подтверждение пароля':'Confirm password',
   'Повторите пароль':'Enter it again',
   'Показать мастер-пароль':'Show master password',
   'Показать подтверждение пароля':'Show password confirmation',
   'Скрыть мастер-пароль':'Hide master password',
   'Скрыть подтверждение пароля':'Hide password confirmation',
   'Совпадают':'Match',
   'Не совпадают':'No match',
   'Рекомендации по выбору пароля':'Password tips',
   'Это только рекомендации. Подойдёт любой непустой пароль, даже если вы пропустите один пункт или все сразу.':
     'These tips are optional. Any nonempty password will work, even if you skip all three.',
   'От 15 символов':'At least 15 characters',
   'Без повторов вроде «ааа»':'Avoid repeats like “aaa”',
   'Без сочетаний вроде «1234» или «qwerty»':'Avoid patterns like “1234” or “qwerty”',
   'Составьте уникальную фразу из случайных слов. Заглавные буквы, цифры и спецсимволы необязательны.':
     'Try a unique phrase made of random words. Uppercase letters, numbers and symbols are optional.',
   'Источники на английском':'References',
   'OWASP ASVS, раздел 6.2. Открыть в браузере':'Open OWASP ASVS section 6.2 in your browser',
   'ITU-T X.1283, раздел 6.3. Открыть PDF в браузере':'Open ITU-T X.1283 section 6.3 as a PDF in your browser',
   'Сохраните мастер-пароль.':'Keep your master password safe.',
   'Он нужен для входа на других устройствах. Изменить или восстановить его нельзя.':
     'You’ll need it on your other devices. You can’t change or recover it.',
   'Уже есть хранилище?':'Already have a vault?',
   'По Wi-Fi':'Wi-Fi',
   'Подключить по Wi-Fi':'Connect over Wi-Fi',
   'Открыть файл на WebDAV':'Open a file on WebDAV',
   'Подключение по Wi-Fi':'Connect over Wi-Fi',
   'В одной доверенной сети откройте настройки Velin на главном устройстве. Включите раздачу по Wi-Fi. Для каждой попытки нужен новый код.':
     'Use the same trusted network. On your main device, open Settings and choose Share over Wi-Fi. Each attempt needs a new code.',
   'Сканировать QR-код':'Scan QR code',
   'IP-адрес главного устройства':'Main device IP address',
   'Код подключения · 26 символов':'Pairing code · 26 characters',
   'Показать код подключения · 26 символов':'Show pairing code',
   'Подключить':'Connect',
   'Создать новое':'Create a new vault',

   'На устройстве':'On this device',
   'Настроить синхронизацию':'Set up sync',
   'Сервисы':'Services',
   'Сервис или аккаунт':'Service or account',
   'Поиск сервиса или аккаунта':'Search services or accounts',
   'Добавить сервис':'Add service',
   'Заблокировать':'Lock vault',
   'К списку':'Back to list',
   'К сервисам':'Back to services',
   'Личный':'Personal',
   'Рабочий':'Work',
   'Изменить':'Edit',
   'Пароль':'Password',
   'Код восстановления':'Recovery code',
   'Значение скрыто':'Hidden value',
   'Показать':'Show',
   'Скопировать':'Copy',
   'Закрыть':'Close',
   'Быстрая вставка':'Quick fill',
   'Проверьте, кому передаёте данные.':'Check the destination before filling.',
   'После вставки хранилище остаётся открытым. Для блокировки выберите «Заблокировать» в меню значка приложения.':
     'The vault stays unlocked after a fill. To lock it, choose Lock from the tray or menu bar icon.',

   'Настройки':'Settings',
   'Защита':'Security',
   'Автоблокировка через 5 минут бездействия. Буфер обмена доступен другим приложениям. Через 30 секунд приложение попробует очистить его.':
     'The vault locks after 5 minutes of inactivity. Other apps can read the clipboard. Velin tries to clear it after 30 seconds.',
   'Синхронизация':'Sync',
   'Синхронизировать':'Sync now',
   'Используйте доверенную домашнюю сеть. Оба устройства должны быть разблокированы в Velin.':
     'Use a trusted home network. Keep Velin unlocked on both devices.',
   'Раздавать по Wi-Fi':'Share over Wi-Fi',
   'Подключиться':'Connect',
   'Подключить WebDAV':'Connect to WebDAV',
   'Раздача по Wi-Fi':'Sharing over Wi-Fi',
   'На другом устройстве выберите «По Wi-Fi» на первом экране. Оставьте оба хранилища открытыми в доверенной сети.':
     'On the other device, select Wi-Fi on the first screen. Keep both vaults unlocked on a trusted network.',
   'Показать код':'Show code',
   'Остановить раздачу':'Stop sharing',
   'Добавить устройство':'Add device',
   'На другом устройстве отсканируйте QR-код или введите адрес и код вручную. Код одноразовый, не пересылайте его.':
     'On the other device, scan the QR code or enter the address and code manually. Keep this one-time code private.',
   'Одноразовый QR-код':'One-time QR code',
   'Закрыть код':'Close code',
   'Подключено по Wi-Fi':'Connected over Wi-Fi',
   'Оставьте оба хранилища открытыми в одной сети. При смене IP-адреса отключите синхронизацию и подключитесь заново.':
     'Keep both vaults open on the same network. If the IP address changes, disconnect and reconnect.',
   'Отключить на устройстве':'Disconnect this device',
   'Вход с телефона':'Unlock with phone',
   'Откройте настройки Velin на привязанном телефоне в той же сети. Выберите «Подтвердить вход на компьютере» и отсканируйте код.':
     'On your paired phone, join the same network and open Velin Settings. Choose Approve desktop unlock and scan the code.',
   'QR-код для входа':'Unlock QR code',
   'Ввести мастер-пароль':'Enter master password',
   'Отпечаток или код экрана':'Fingerprint or screen lock',
   'Вход на этом телефоне включён.':'Quick unlock is on for this phone.',
   'Включить быстрый вход':'Enable quick unlock',
   'Отключить быстрый вход':'Disable quick unlock',
   'Сканируйте код входа только со своего компьютера. Сначала разрешите вход для этого телефона в настройках компьютера.':
     'Only scan a code on your own computer. First allow this phone to unlock Velin in desktop Settings.',
   'Подтвердить вход на компьютере':'Approve desktop unlock',

   'Импорт паролей из CSV':'Import passwords from CSV',
   'Импорт из CSV':'Import passwords from CSV',
   'Выберите файл с паролями, экспортированный из браузера. Поддерживаются файлы CSV в UTF-8 до 4 МБ.':
     'Choose the password file you exported from your browser. Use a UTF-8 CSV file up to 4 MB.',
   'CSV хранит пароли открытым текстом. После проверки импорта удалите файл и его копии.':
     'CSV files contain plaintext passwords. After checking the import, delete the file and all copies.',
   'Выбрать файл':'Choose file',
   'Поиск по сервису, логину или сайту':'Search by service, username or website',
   'Поиск по импорту':'Search imported entries',
   'Выбрать все':'Select all',
   'Уже есть':'Duplicate',
   'Назад':'Back',
   'Далее':'Next',
   'Отмена':'Cancel'
 };
 const cyrillic = /\p{Script=Cyrillic}/u;
 function translate(text) {
   if (!cyrillic.test(text)) return text;
   const key = text.trim();
   const value = labels[key] ?? key
     .replace(/^(\d+) символ(?:а|ов)?$/, (_,n)=>n+' character'+(n==='1'?'':'s'))
     .replace(/ — (не )?выполнено$/, (_,no)=>no?' — not met':' — met')
     .replace(/^Код действует ещё (\d+) с$/, 'Code expires in $1 s')
     .replace(/^Код действует /, 'Code expires in ')
     .replace(/^Обновлено в /, 'Updated at ')
     .replace(/^ID устройства /, 'Device ID ')
     .replace(/^Импортировать · /, 'Import · ')
     .replace(/^Записей · (\d+)\s+Совпадений · (\d+)\s+Пропущено · (\d+)$/, 'Entries · $1　Duplicates · $2　Skipped · $3');
   return text.replace(key,value);
 }
 const attributes = ['placeholder','title','aria-label','alt'];
 function update() {
   const walker=document.createTreeWalker(document.body,NodeFilter.SHOW_TEXT);
   while(walker.nextNode()){
     const node=walker.currentNode;
     const translated=translate(node.data);
     if(node.data!==translated)node.data=translated;
   }
   for(const el of document.querySelectorAll('[placeholder],[title],[aria-label],[alt]')){
     for(const name of attributes){
       const value=el.getAttribute(name);
       if(!value)continue;
       const translated=translate(value);
       if(value!==translated)el.setAttribute(name,translated);
     }
   }
 }
 document.documentElement.lang='en';
 update();
 // Keep countdowns, search results and match messages in English between
 // the preflight check and Chromium taking a frame.
 new MutationObserver(update).observe(document.body,{
   subtree:true,childList:true,characterData:true,attributeFilter:attributes
 });
};

const {chromium} = require('playwright');
const path = require('path');
const {pathToFileURL} = require('url');
const assert = require('node:assert/strict');
(async()=>{
 const browser=await chromium.launch({channel:'chromium',headless:true});
 try {
 const page=await browser.newPage();
 page.setDefaultTimeout(2800);
 const errors=[];
 page.on('console', m=> {if(m.type() === 'error') errors.push(m.text());});
 page.on('pageerror', e=>errors.push(String(e)));
 await page.addInitScript({path:path.resolve(__dirname,'fixture.js')});
 const capture=async (name)=>{ if(process.env.VELIN_CAPTURE) await page.screenshot({path:path.resolve(process.env.VELIN_CAPTURE,name+'.png')}); };
 const open=async (hash,width=980,height=690)=>{await page.setViewportSize({width,height});await page.goto('about:blank');await page.goto(pathToFileURL(path.resolve(__dirname,'../../ui/index.html')).href+'#'+hash);await page.waitForTimeout(110);};
 const act=async (name)=>page.locator('[data-act='+name+']:visible').first().click();
 const emptyVault=async view=>{
   assert.equal(await view.locator('#home [data-act=add]:visible').count(),1);
   assert.equal(await view.locator('.brand,.logo,#search:visible,.directory:visible').count(),0);
   assert.doesNotMatch(await view.innerText('#home'),/Пока нет записей|Добавьте первый сервис|Velin/);
   const pane=await view.locator('.panes').boundingBox();
   const block=await view.locator('#detail .empty').boundingBox();
   assert.ok(Math.abs((pane.x+pane.width/2)-(block.x+block.width/2))<1);
   assert.ok(Math.abs((pane.y+pane.height/2)-(block.y+block.height/2))<1);
 };
 const fullRows=async()=>{
   const widths=await page.locator('dialog .setting > button, dialog .link-options > button').evaluateAll(nodes=>
     nodes.map(el=>[el.dataset.act,el.offsetWidth,el.parentElement.clientWidth]));
   assert.ok(widths.length>0);
   for(const [name,width,parent] of widths) assert.ok(Math.abs(width-parent)<=1,name+' should fill its row');
 };
 const settingsFit=async()=>{
   await fullRows();
   assert.ok(await page.locator('dialog.settings').evaluate(el=>
     el.scrollHeight<=el.clientHeight && el.scrollWidth<=el.clientWidth));
 };
 const checkDropdown=async selector=>{
   assert.ok(await page.locator(selector).evaluate(el=>{
     const arrow=getComputedStyle(el.parentElement,'::after');
     const inset=parseFloat(arrow.right);
     return inset>=12 && arrow.pointerEvents==='none' &&
       parseFloat(getComputedStyle(el).paddingRight)>=inset+16 &&
       el.offsetHeight===el.closest('label').offsetHeight;
   }),selector+' should leave space for the arrow and stay on one row');
 };
 const checkHint=async selector=>{
   assert.ok(await page.locator(selector).evaluate(el=>{
     const style=getComputedStyle(el),font=getComputedStyle(el,'::placeholder');
     const ctx=document.createElement('canvas').getContext('2d');
     ctx.font=font.fontWeight+' '+font.fontSize+' '+font.fontFamily;
     const width=el.clientWidth-parseFloat(style.paddingLeft)-parseFloat(style.paddingRight);
     return width>=ctx.measureText(el.placeholder).width;
   }),selector+' should fit the entire placeholder');
 };
 const authSubmit=page.locator('#auth button[type=submit]');
 const master=page.locator('#master');
 const confirmation=page.locator('#confirm');
 const confirmationEye=page.locator('#auth [data-act=eye]').nth(1);
 const authStats=()=>page.evaluate(()=>window.authMock);
 const checkJoinButtons=async()=>{
  await page.mouse.move(0,0);
  const read=action=>page.locator('[data-act='+action+']').evaluate(el=>{
   const {width,height}=el.getBoundingClientRect();
   return {width,height,background:getComputedStyle(el).background};
  });
  const lan=await read('joinLan');
  assert.ok(lan.width>0 && lan.height>0);
  assert.ok(!lan.background.startsWith('rgba(0, 0, 0, 0)'));
  assert.deepEqual(await read('join'),lan);
 };
 const assertPair=async(first,second)=>{
  assert.equal(await master.inputValue(),first);
  assert.equal(await confirmation.inputValue(),second);
  assert.equal(await confirmation.isVisible(),true);
  assert.equal(await confirmation.evaluate(el=>el.required),true);
 };
 const resized=async(mode,after=0)=>{
  await page.waitForFunction(({mode,after})=>window.authMock.resizes.slice(after)
   .some(event=>event.mode===mode && Number.isFinite(event.height) && event.height>0),{mode,after});
 };
 const noAutofill=async()=>{
  await master.waitFor();
  assert.equal(await master.inputValue(),'');
  assert.equal(await master.getAttribute('type'),'password');
  assert.equal(await page.locator('#confirm,#master-count,#password-advice-toggle,#password-advice').count(),0);
 };
 const toggle=page.locator('#password-advice-toggle');
 const advice=page.locator('#password-advice');
 const count=async()=>{
  const text=(await page.textContent('#master-count')).trim();
  return text?Number(text.match(/\d+/)?.[0]):0;
 };
 const match=async()=>page.locator('#match, .match').innerText();
 const checkAdvice=async expanded=>{
  assert.equal(await toggle.getAttribute('aria-expanded'),String(expanded));
  assert.equal(await advice.evaluate(el=>el.inert || el.hidden),!expanded);
 };
 const freshPair=async()=>{
  await assertPair('','');
  assert.equal(await master.evaluate(el=>el.required),true);
  assert.equal(await master.getAttribute('type'),'password');
  assert.equal(await confirmation.getAttribute('type'),'password');
  assert.equal(await page.locator('#auth input[type=checkbox],#auth [data-act=generateMaster]').count(),0);
  assert.equal(await count(),0);
  await checkAdvice(false);
 };
 const states=()=>advice.locator('li').evaluateAll(rows=>rows.map(el=>el.dataset.state));
 const submitForm=()=>page.locator('#auth').evaluate(form=>form.requestSubmit());

 // The two empty inputs are required. The optional tips never gate creation.
 await open('new',438,760);
 await freshPair();
 await checkJoinButtons();
 await resized('auth');
 const motion=()=>page.evaluate(()=>document.getAnimations().map(anim=>anim.transitionProperty||anim.animationName));
 await page.emulateMedia({reducedMotion:'reduce'});
 await toggle.click();
 await checkAdvice(true);
 assert.deepEqual(await motion(),[]);
 const fullHeight=await advice.evaluate(el=>el.offsetHeight);
 await toggle.click();
 assert.equal(await advice.evaluate(el=>el.offsetHeight),0);
 assert.deepEqual(await motion(),[]);
 await page.emulateMedia({reducedMotion:'no-preference'});
 await page.waitForFunction(()=>window.authMock.resizes.at(-1).height===Math.ceil(document.querySelector('.auth').getBoundingClientRect().height));
 await submitForm();
 assert.equal((await authStats()).creates,0);
 const initialHeight=(await authStats()).resizes.at(-1).height;
 const beforeExpansion=(await authStats()).resizes.length;
 const partial=await toggle.evaluate(button=>{
  button.click();
  const box=document.querySelector('#password-advice');
  const transition=box.getAnimations().find(anim=>anim.transitionProperty==='grid-template-rows');
  transition.currentTime=100;
  return box.getBoundingClientRect().height;
 });
 assert.ok(partial>0 && partial<fullHeight);
 await checkAdvice(true);
 await page.waitForFunction(h=>window.authMock.resizes.at(-1).height>h,initialHeight);
 await page.evaluate(()=>Promise.all(document.getAnimations().map(anim=>anim.finished)));
 assert.equal((await authStats()).resizes.length,beforeExpansion+1);
 assert.deepEqual(await states(),['idle','idle','idle']);
 const fourteen='Мост!Лиса?Роза';
 assert.equal(fourteen.length,14);
 for(const [text,expected] of [
  [fourteen,['fail','pass','pass']],
  [fourteen+'7',['pass','pass','pass']],
  [fourteen+'🦉',['pass','pass','pass']],
  [fourteen+'ааа',['pass','fail','pass']],
  [fourteen+'1234',['pass','pass','fail']],
  [fourteen+'qwerty',['pass','pass','fail']],
  ['ааа1234',['fail','fail','fail']],
  ['', ['idle','idle','idle']]
 ]){
  await master.fill(text);
  assert.equal(await count(),Array.from(text).length);
  assert.deepEqual(await states(),expected,text);
 }
 await master.fill(fourteen);
 await submitForm();
 assert.equal((await authStats()).creates,0);
 await confirmation.fill(fourteen);
 await act('eye');
 assert.equal(await master.getAttribute('type'),'text');
 assert.equal(await confirmation.getAttribute('type'),'password');
 await confirmationEye.click();
 assert.equal(await confirmation.getAttribute('type'),'text');
 await act('eye');
 assert.equal(await master.getAttribute('type'),'password');
 assert.equal(await confirmation.getAttribute('type'),'text');
 await confirmationEye.click();
 assert.equal(await confirmation.getAttribute('type'),'password');
 await assertPair(fourteen,fourteen);
 assert.match(await match(),/^Совпадают$/i);
 for (const guide of ['owasp','itu']) {
  await advice.locator('[data-act=passwordGuide][data-guide='+guide+']').click();
 }
 assert.deepEqual((await authStats()).guides,['owasp','itu']);
 assert.equal((await authStats()).creates,0);
 await toggle.click();
 await checkAdvice(false);
 await page.waitForFunction(()=>document.querySelector('#password-advice').offsetHeight===0);
 await page.waitForFunction(h=>window.authMock.resizes.at(-1).height===h,initialHeight);
 await assertPair(fourteen,fourteen);
 await master.fill('ааа1234');
 await confirmation.fill('ааа1234');
 await toggle.click();
 await checkAdvice(true);
 await assertPair('ааа1234','ааа1234');
 assert.deepEqual(await states(),['fail','fail','fail']);
 await authSubmit.click();
 await page.waitForSelector('#home');
 await resized('main');
 assert.equal((await authStats()).creates,1);
 assert.equal((await authStats()).masterLength,7);
 await act('lock');
 await noAutofill();
 console.log('blank fields, independent visibility, Unicode length, guides, resize and non-blocking advice OK');

 // Enter the confirmation first, then fix only the master after a mismatch.
 await open('new');
 await freshPair();
 await confirmation.fill('a');
 await assertPair('','a');
 await submitForm();
 assert.equal((await authStats()).creates,0);
 await master.fill('b');
 await assertPair('b','a');
 assert.match(await match(),/^Не совпадают$/i);
 await authSubmit.click();
 await page.waitForSelector('#auth .error:not(:empty)');
 await assertPair('b','a');
 assert.equal(await confirmation.getAttribute('aria-invalid'),'true');
 assert.ok(await confirmation.evaluate(el=>document.activeElement===el));
 assert.equal((await authStats()).creates,0);
 await master.fill('a');
 await assertPair('a','a');
 assert.equal(await confirmation.getAttribute('aria-invalid'),null);
 assert.match(await match(),/^Совпадают$/i);
 await authSubmit.click();
 await page.waitForSelector('#home');
 assert.equal((await authStats()).masterLength,1);
 console.log('confirmation-first editing, mismatch and independent master correction OK');

 // Routes discard both fields, the reveal state and the previous advice state.
 await open('locked');
 await noAutofill();
 await open('new');
 await resized('auth');
 for(const route of ['join','joinLan']){
  await freshPair();
  await master.fill('manual-fixture');
  await confirmation.fill('manual-fixture');
  await act('eye');
  await toggle.click();
  const beforeJoin=(await authStats()).resizes.length;
  await act(route);
  await resized('auth',beforeJoin);
  await noAutofill();
  await master.fill('join-fixture');
  await act('create');
 }
 await freshPair();
 console.log('unlock, WebDAV, Wi-Fi and return to setup always start empty OK');

 // Whitespace alone is empty. Leading and trailing spaces in a passphrase count.
 await master.fill('   ');
 await confirmation.fill('   ');
 await authSubmit.click();
 await page.waitForSelector('#auth .error:not(:empty)');
 assert.equal((await authStats()).creates,0);
 assert.equal(await master.getAttribute('aria-invalid'),'true');
 await master.fill(' x ');
 await confirmation.fill(' x ');
 assert.equal(await master.getAttribute('aria-invalid'),null);
 await authSubmit.click();
 await page.waitForSelector('#home');
 assert.equal((await authStats()).masterLength,3);
 console.log('spaces alone rejected, meaningful spaces preserved OK');

 // Editing only the confirmation clears the mismatch. Even one character works.
 await open('new');
 await master.fill('x');
 await assertPair('x','');
 await confirmation.fill('y');
 await authSubmit.click();
 await page.waitForSelector('#auth .error:not(:empty)');
 assert.equal((await authStats()).creates,0);
 await assertPair('x','y');
 await confirmation.fill('x');
 await assertPair('x','x');
 await authSubmit.click();
 await page.waitForSelector('#home');
 assert.equal((await authStats()).creates,1);
 assert.equal((await authStats()).masterLength,1);
 console.log('mismatch rejection and 1-character master OK');
 await emptyVault(page);
 await act('add');
 await page.fill('#name','Steam <b>x</b>');
 await page.locator('.field-value').first().fill('test');
 await page.locator('[data-act=generate]').nth(1).click();
 await page.waitForFunction(()=>document.querySelectorAll('.field-value')[1].value);
 await page.waitForSelector('#edit .strength[data-score]');
 await act('field');await page.locator('.field-name').last().fill('abc');
 await page.locator('.field-value').last().fill('abc');
 await page.locator('#edit button[type=submit]').click();
 await page.waitForSelector('#detail .field');
 assert.equal(await page.locator('#detail h2').textContent(),'Steam <b>x</b>');
 await page.fill('#search','no-match');
 assert.equal(await page.locator('.empty:visible, .empty-search:visible').count(),1);
 await page.setViewportSize({width:390,height:720});
 assert.equal(await page.locator('.empty-search:visible').count(),1);
 await page.setViewportSize({width:920,height:720});
 await act('resetSearch');
 assert.equal(await page.inputValue('#search'),'');
 await act('reveal');await page.waitForSelector('.exposed');
 assert.equal(await page.locator('.exposed').textContent(),'test');
 await act('copy');assert.deepEqual(await page.evaluate(()=>window.copied),{entry:'7',index:0});
 await act('edit');await act('delete');await page.click('.remove');
 await page.waitForSelector('#detail .empty');
 await emptyVault(page);
 await act('lock');
 await page.waitForSelector('#master');
 console.log('create, save, generator, reveal, copy, delete, lock OK');
 await open('quick',480,510);
 await resized('quick');
 assert.equal(await page.locator('.picker kbd, .picker footer, .service .avatar, .service small').count(),0);
 await page.fill('#search','ste');
 await page.keyboard.press('Enter');await page.keyboard.press('ArrowDown');await page.keyboard.press('Enter');
 assert.deepEqual(await page.evaluate(()=>window.inserted),{entry:'0',index:1});
 await page.evaluate(()=>window.receive({event:'filled'}));
 assert.equal(await page.locator('#app *').count(),0);
 await page.evaluate(()=>window.switchMode(true));
 await page.waitForSelector('.picker #search');
 assert.equal(await page.inputValue('#search'),'');
 assert.equal(await page.locator('#master').count(),0);
 await page.keyboard.press('Enter');await page.keyboard.press('Enter');
 await page.waitForFunction(()=>window.inserted.index===0);
 await page.evaluate(()=>window.receive({event:'filled'}));
 await page.evaluate(()=>window.switchMode(true));
 await page.waitForSelector('.picker #search');
 await page.keyboard.press('Escape');
 assert.equal(await page.evaluate(()=>window.hiddenTest),true);
 console.log('quick OK');
 await open('normal',320,640);
 await act('add');await page.fill('#name','Test fields');
 await page.locator('.field-name').first().fill('X'.repeat(128));
 await page.locator('.field-value').first().fill('fixture');
 await page.locator('.field-value').last().fill('other fixture');
 await page.click('#edit .primary');
 await page.waitForSelector('dialog',{state:'hidden'});
 await page.evaluate(()=>window.switchMode(true));
 await page.fill('.picker #search','Test fields');await act('select');
 const longField=page.locator('[data-act=insert]').first();
 assert.ok(await longField.evaluate(el=>{
   const label=el.querySelector('strong'), arrow=el.querySelector(':scope > svg');
   return label.textContent.length===128 && label.scrollWidth<=label.clientWidth &&
     label.scrollHeight<=label.clientHeight &&
     el.getBoundingClientRect().right-arrow.getBoundingClientRect().right>=12;
 }));
 console.log('quick fill keeps long field labels clear of the arrow OK');
 // Exercise real coarse-pointer media queries, keyboard-free taps, and single-character corrections.
 const touch=await browser.newPage({viewport:{width:320,height:640},hasTouch:true,isMobile:true});
 await touch.addInitScript({path:path.resolve(__dirname,'fixture.js')});
 await touch.goto(pathToFileURL(path.resolve(__dirname,'../../ui/index.html')).href+'#android-new');
 await touch.waitForSelector('#confirm');
 assert.ok(await touch.locator('#password-advice-toggle').evaluate(el=>
   el.getBoundingClientRect().right-el.querySelector('svg').getBoundingClientRect().right>=12));
 const dimensions=()=>touch.evaluate(()=>['#master','#confirm','#password-advice-toggle','#auth .primary','[data-act=join]'].map(s=>document.querySelector(s).getBoundingClientRect().y));
 const initialPositions=await dimensions();
 assert.ok(await touch.locator('#app').evaluate(el=>el.scrollHeight<=el.clientHeight&&el.scrollWidth<=el.clientWidth));
 assert.ok(await touch.locator('.setup [data-act=eye],.setup .primary,.open-existing button').evaluateAll(nodes=>nodes.every(el=>el.offsetWidth>=48&&el.offsetHeight>=48)));
 const proposedTouch='Fixture!Forest?8';
 for(const field of ['#master','#confirm']){
   assert.equal(await touch.inputValue(field),'');
   await touch.fill(field,proposedTouch);
 }
 await touch.tap('[aria-label="Показать мастер-пароль"]');
 await touch.tap('[aria-label="Показать подтверждение пароля"]');
 for(const field of ['#master','#confirm']){
   await touch.locator(field).evaluate(el=>{el.focus();el.setSelectionRange(3,4);});
   await touch.keyboard.insertText('R');
   assert.equal(await touch.inputValue(field),proposedTouch.slice(0,3)+'R'+proposedTouch.slice(4));
   assert.equal(await touch.locator('#match, .match').innerText(),field==='#master'?'Не совпадают':'Совпадают');
   assert.deepEqual(await dimensions(),initialPositions);
 }
 await touch.tap('#password-advice-toggle');
 await touch.waitForSelector('#password-advice li[data-state=pass]');
 assert.ok(await touch.locator('#app').evaluate(el=>el.scrollWidth<=el.clientWidth));
 await touch.tap('#password-advice-toggle');
 assert.equal(await touch.inputValue('#master'),await touch.inputValue('#confirm'));
 await touch.tap('#auth .primary');
 await touch.waitForSelector('#home');
 await touch.waitForSelector('#skip-device-offer');
 assert.equal(await touch.isChecked('#skip-device-offer'),false);
 assert.ok(await touch.locator('.device-offer').evaluate(el=>
   el.scrollHeight<=el.clientHeight && el.scrollWidth<=el.clientWidth &&
   el.querySelector('label').offsetHeight>=44));
 await touch.tap('.device-offer .actions .soft');
 await emptyVault(touch);
 await touch.tap('#detail [data-act=add]');
 await touch.waitForSelector('#edit');
 await touch.close();
 console.log('touch targets, 320px fit, match status and one-character edits without layout shifts OK');
 await open('android-new',320,640);
 await freshPair();
 await checkJoinButtons();
 await master.fill(proposedTouch);
 await act('eye');
 assert.equal(await master.evaluate(input=>input.scrollWidth<=input.clientWidth),true);
 await page.setViewportSize({width:360,height:690});
 await act('joinLan');await noAutofill();await capture('android.lan');
 assert.equal((await authStats()).resizes.length,0);
 await page.evaluate(()=>window.scan='https://invalid');
 await act('scanQr');await page.waitForSelector('.error:not(:empty)');
 assert.equal(await page.inputValue('#address'),'');
 await page.evaluate(()=>window.scan=null);
 await act('scanQr');await page.waitForFunction(()=>document.querySelector('#address').value);
 assert.equal(await page.inputValue('#address'),'192.168.1.23');
 assert.equal(await page.inputValue('#code'),'ABCDEFGHIJKLMNOPQRSTUVWXYZ');
 await page.fill('#master','hello, world!');
 await page.locator('#auth button[type=submit]').click();
 await page.waitForSelector('.service');
 const offer=page.locator('dialog.device-offer[open]');
 const signIn=async()=>{
   await master.fill('test only');
   await authSubmit.click();
   await page.waitForSelector('#home');
 };
 await offer.waitFor();
 assert.equal((await authStats()).enrollments,0);
 await offer.locator('.actions .soft').click();
 await act('lock');
 await signIn();
 await offer.waitFor();
 await page.waitForSelector('#sync:enabled');
 assert.equal((await authStats()).dismissals,0);
 await page.check('#skip-device-offer');
 assert.equal(await offer.locator('.actions .soft').innerText(),'Закрыть');
 await page.keyboard.press('Escape');
 await offer.waitFor({state:'hidden'});
 assert.equal((await authStats()).dismissals,1);
 await act('lock');
 // Simulate a fresh read of native preferences before another sign-in.
 await page.evaluate(()=>window.receive({event:'locked'}));
 await signIn();
 assert.equal(await offer.count(),0);
 await page.waitForSelector('#sync:enabled');
 await act('settings');await act('enableDevice');
 await page.waitForSelector('[data-act=disableDevice]');
 assert.equal((await authStats()).enrollments,1);
 console.log('Android pairing, later, opt-out and manual enrollment OK');
 await open('android-new',360,690);
 await act('join');
 await page.fill('#url','https://dav.example/test');
 await page.fill('#login','fixture');
 await page.fill('#password','fixture');
 await signIn();
 await page.check('#skip-device-offer');
 await offer.locator('.actions .soft').click();
 await offer.waitFor({state:'hidden'});
 assert.equal((await authStats()).dismissals,1);
 assert.equal((await authStats()).enrollments,0);
 console.log('Android WebDAV sign-in and explicit opt-out OK');
 await open('android-locked',390,730);
 assert.equal(await offer.count(),0);
 await page.evaluate(()=>window.authMock.fail='unlock');
 await master.fill('test only');await authSubmit.click();
 await page.waitForSelector('#auth .error:not(:empty)');
 assert.equal(await offer.count(),0);
 await page.evaluate(()=>window.authMock.fail='enableDevice');
 await signIn();
 await act('enableDevice');
 await offer.locator('.error:not(:empty)').waitFor();
 assert.equal((await authStats()).enrollments,0);
 await page.evaluate(()=>window.authMock.fail=null);
 await act('enableDevice');
 await offer.waitFor({state:'hidden'});
 assert.equal((await authStats()).enrollments,1);
 assert.equal(await page.locator('dialog[open]').count(),0);
 await act('lock');await act('unlockDevice');
 await page.waitForSelector('#home');
 assert.equal(await offer.count(),0);
 await act('lock');await signIn();
 assert.equal(await offer.count(),0);
 await open('android-locked',360,690);
 await signIn();
 await page.check('#skip-device-offer');
 await page.evaluate(()=>window.authMock.fail='dismissDeviceOffer');
 await offer.locator('.actions .soft').click();
 await offer.locator('.error:not(:empty)').waitFor();
 assert.equal((await authStats()).dismissals,0);
 await page.evaluate(()=>window.authMock.fail=null);
 await offer.locator('header .tool').click();
 await offer.waitFor({state:'hidden'});
 assert.equal((await authStats()).dismissals,1);
 await open('android-locked-unavailable',360,690);
 await signIn();
 assert.equal(await offer.count(),0);
 console.log('Android prompt only after successful master sign-in, cancellation, retry and unsupported device OK');
 await open('android-client',360,690);
 await page.waitForSelector('#sync:enabled');
 await act('settings');
 await fullRows();
 await checkDropdown('#idle');
 await act('autofill');await act('enableAutofill');
 assert.equal((await authStats()).autofill,true);
 await page.click('dialog [data-act=settings]');
 assert.equal(await page.locator('[data-act=approveDesktop]').count(),0);
 await act('enableDevice');
 await act('approveDesktop');
 await page.waitForSelector('dialog',{state:'hidden'});
 assert.equal((await authStats()).approved,true);
 await act('lock');
 await act('unlockDevice');
 await page.waitForSelector('#home');
 await page.waitForSelector('#sync:enabled');
 await act('settings');
 await act('disableDevice');
 await page.waitForSelector('[data-act=enableDevice]');
 await act('dismiss');await act('lock');await noAutofill();
 assert.equal(await page.locator('[data-act=unlockDevice]').count(),0);
 await signIn();
 assert.equal(await offer.count(),0);
 console.log('optional Android device authentication and approval OK');
 for(const os of ['windows','macos','android']){
   await open(os+'-locked-enrolled',390,740);
   await page.waitForSelector('#home');
   assert.equal((await authStats()).prompts,1);
   await act('lock');
   await page.waitForSelector('#master');
   await page.evaluate(()=>window.receive({event:'locked'}));
   await page.waitForTimeout(140);
   assert.equal((await authStats()).prompts,1);
   await page.evaluate(()=>window.switchMode(false));
   await page.waitForSelector('#home');
   assert.equal((await authStats()).prompts,2);
   await open(os+'-locked-enrolled-cancel-auth');
   await page.waitForSelector('#auth .error:not(:empty)');
   await page.evaluate(()=>window.dispatchEvent(new Event('focus')));
   await page.waitForTimeout(125);
   assert.equal((await authStats()).prompts,1);
   await signIn();
   assert.equal(await offer.count(),0);
 }
 for(const suffix of ['manual','unavailable']){
   await open('android-locked-enrolled-'+suffix);
   await page.waitForSelector('#master');
   assert.equal((await authStats()).prompts,0);
 }
 await open('windows-locked-enrolled-manual');
 await page.evaluate(()=>{location.hash='windows-locked-enrolled';window.switchMode(true)});
 await page.waitForSelector('#options');
 assert.equal((await authStats()).prompts,1);
 console.log('single system prompt, app / tray / quick launch, cancel, manual and idle lock OK');
 for(const [os,width] of [['windows',920],['android',320],['macos',980]]){
   await open(os,width,700);
   assert.equal((await authStats()).updateReads,1);
   assert.equal(await page.isVisible('#update-ready'),false);
   await act('settings');
   if(os!=='android')await settingsFit();
   assert.ok(await page.locator('dialog header').first().evaluate(h=>h.scrollWidth<=h.clientWidth));
   await act('updates');
   await page.waitForSelector('#auto-update:enabled');
   assert.equal(await page.isChecked('#auto-update'),true);
   await page.uncheck('#auto-update');
   await page.waitForSelector('#auto-update:enabled');
   assert.equal((await authStats()).automatic,false);
   await page.evaluate(()=>window.authMock.fail='checkUpdate');
   await act('checkUpdate');
   await page.waitForSelector('#updates .error:not(:empty)');
   assert.equal(await page.isVisible('#updates .primary'),false);
   await page.evaluate(()=>window.authMock.fail=null);
   await act('checkUpdate');
   await page.waitForSelector('#updates .primary:enabled');
   assert.equal((await authStats()).install,undefined);
   assert.match(await page.innerText('#update-message'),/0\.1\.12/);
   assert.ok(await page.locator('dialog').evaluate(el=>el.scrollWidth<=el.clientWidth));
   await act('dismiss');await page.click('#update-ready');
   assert.equal(await page.isChecked('#auto-update'),false);
   await act('installUpdate');
   await page.waitForFunction(()=>window.authMock.install==='0.1.12');
 }
 console.log('update settings, opt-out, offline retry, narrow layouts and installation with consent OK');
 for(const [os,name] of [['windows','Windows Hello'],['macos','Touch ID']]){
   await open(os,920,720);
   await act('settings');await settingsFit();
   await checkDropdown('#idle');
   await page.selectOption('#idle','240');
   await page.waitForSelector('#idle:enabled');
   await act('methods');
   await fullRows();
   assert.ok((await page.innerText('dialog')).includes(name));
   await act('enableDevice');
   await page.fill('#enroll-master','fixture');
   await page.click('#enroll .primary');
   await act('enableToken');
   await checkDropdown('#token-slot');
   assert.equal(await page.inputValue('#token-slot'),'2');
   await page.fill('#enroll-master','fixture');
   await page.click('#enroll .primary');
   await page.waitForSelector('[data-act=disableToken]');
   await act('dismiss');await act('lock');
   await noAutofill();await act('unlockDevice');
   await act('settings');assert.equal(await page.inputValue('#idle'),'240');
   await act('dismiss');await act('lock');await act('unlockToken');
   await act('settings');await act('methods');await act('disableToken');await act('disableDevice');
   await page.waitForSelector('[data-act=enableDevice]');
   await act('dismiss');await act('lock');await noAutofill();
   assert.equal(await page.locator('[data-act=unlockDevice],[data-act=unlockToken]').count(),0);
 }
 console.log('desktop system verification, token choices and idle settings OK');
 await open('normal');
 await act('settings');await act('hostLan');
 await act('enablePhone');await page.click('dialog form .primary');
 await page.waitForSelector('[data-act=disablePhone]');
 await act('dismiss');await act('lock');await act('beginPhone');
 await page.waitForSelector('#phone-code canvas');
 await act('cancelPhone');await noAutofill();
 assert.equal((await authStats()).cancelled,true);
 await page.evaluate(()=>window.allowPhone=true);
 await act('beginPhone');
 await page.waitForSelector('#home');
 await page.waitForSelector('#sync:enabled');
 await act('settings');await act('disablePhone');await page.click('dialog form .primary');
 await page.waitForSelector('[data-act=enablePhone]');
 await act('dismiss');await act('lock');await noAutofill();
 assert.equal(await page.locator('[data-act=beginPhone]').count(),0);
 console.log('desktop opt-in, QR cancellation, polling and fallback OK');
 await open('normal',920,720);
 await act('settings');await settingsFit();await capture('settings');
 await act('hostLan');await page.waitForSelector('[data-act=pairCode]');await settingsFit();await capture('host');
 await checkDropdown('#lan-address');
 await act('pairCode'); await page.waitForSelector('canvas');
 await page.keyboard.press('Escape');
 assert.equal(await page.evaluate(()=>window.cancelPair),true);
 await act('settings');await act('revoke');await page.click('.remove');await page.waitForSelector('.connection');
 assert.equal(await page.locator('.connection .device').count(),0);
 await act('disconnect');await page.click('dialog .primary');await page.waitForSelector('dialog',{state:'hidden'});
 await act('settings');await act('shortcut');await page.keyboard.press('Control+Shift+Y');await page.click('dialog .primary');await page.waitForSelector('dialog',{state:'hidden'});
 assert.equal(await page.locator('#home kbd, #home footer').count(),0);
 await act('settings');
 assert.equal(await page.locator('[data-act=shortcut] kbd').last().textContent(),'Y');
 console.log('host, revoke, shortcut OK');
 await open('macos',320,640);
 await act('add');
 for (const id of ['name','account']) {
   const input=page.locator('#'+id);
   assert.equal(await input.inputValue(),'');
   assert.equal(await input.getAttribute('placeholder'),null);
   assert.equal(await input.evaluate(el=>el.required),id==='name');
 }
 assert.match(await page.locator('#account').evaluate(el=>el.labels[0].textContent),/необязательно/);
 assert.ok(await page.locator('.field-name').first().evaluate(el=>{
   const style=getComputedStyle(el);
   return style.paddingLeft===style.paddingRight&&parseFloat(style.paddingRight)>=8;
 }));
 await act('dismiss');await act('settings');await act('connect');
 await checkHint('#url');
 await act('dismiss');await act('settings');await act('shortcut');
 await page.keyboard.press('Meta+Control+Alt+Shift+Space');
 assert.equal(await page.locator('.recorder kbd').count(),5);
 assert.ok(await page.locator('.recorder').evaluate(el=>
   Array.from(el.children).every(key=>key.offsetWidth>=key.scrollWidth&&
     el.getBoundingClientRect().right-key.getBoundingClientRect().right>=12)));
 await act('dismiss');await act('settings');await act('import');
 await page.setInputFiles('#csv-file',{name:'example.csv',mimeType:'text/csv',buffer:Buffer.from('fixture')});
 await checkHint('#preview input[type=search]');
 assert.ok(await page.locator('dialog').evaluate(el=>
   el.scrollWidth===el.clientWidth&&el.querySelector('header').scrollWidth===el.querySelector('header').clientWidth));
 console.log('320px editor, WebDAV, long shortcut and CSV margins OK');
 await open('normal',920,720);await act('settings');
 await act('import');await page.setInputFiles('#csv-file',{name:'example.csv',mimeType:'text/csv',buffer:Buffer.from('fixture')});
 await page.waitForSelector('.csv-row');
 await page.click('#preview .all');
 await capture('csv');
 assert.equal(await page.locator('.csv-row input:checked').count(),2);
 assert.equal(await page.locator('img').count(),0);
 await page.fill('#preview input[type=search]','Gog');
 await page.click('#preview .all');
 await page.click('#preview .primary');
 await page.waitForSelector('dialog',{state:'hidden'});
 assert.deepEqual(await page.evaluate(()=>window.indices),[2]);
 console.log('csv OK');
 await open('notes');
 assert.equal(await page.locator('.service .avatar, .service svg, .service small,.detail-title canvas').count(),0);
 const makeImage=async (mimeType,color)=>{
  const bytes=await page.evaluate(async({mimeType,color})=>{
   const canvas=document.createElement('canvas');
   canvas.width=16;canvas.height=8;
   const ctx=canvas.getContext('2d');
   ctx.fillStyle=color;
   ctx.fillRect(0,0,16,8);
   const blob=await new Promise(resolve=>canvas.toBlob(resolve,mimeType));
   return Array.from(new Uint8Array(await blob.arrayBuffer()));
  },{mimeType,color});
  return {name:'fixture.'+mimeType.split('/')[1],mimeType,buffer:Buffer.from(bytes)};
 };
 const png=await makeImage('image/png','#00ff00');
 await act('edit');await page.fill('#account','Личный');
 assert.equal(await page.getAttribute('#avatar-file','accept'),'image/png,image/jpeg,image/webp');
 await page.setInputFiles('#avatar-file',{name:'bad.png',mimeType:'image/png',buffer:Buffer.from('<svg></svg>')});
 await page.waitForSelector('.avatar-error:not(:empty)');
 assert.equal(await page.locator('.avatar-editor canvas').count(),0);
 await page.setInputFiles('#avatar-file',png);
 await page.waitForSelector('.avatar-editor canvas');
 const pixel=(selector,y=24)=>page.locator(selector).evaluate((el,y)=>Array.from(el.getContext('2d').getImageData(24,y,1,1).data),y);
 assert.deepEqual(await pixel('.avatar-editor canvas'),[0,255,0,255]);
 assert.deepEqual(await pixel('.avatar-editor canvas',0),[0,0,0,0]);
 await page.click('#edit .primary');
 await page.waitForSelector('#detail .avatar');
 assert.equal(await page.evaluate(()=>window.lastAvatarLength),12288);
 assert.equal(await page.locator('#services .avatar').count(),1);
 assert.equal(await page.locator('#services .service').last().locator('canvas').count(),0);
 assert.equal(await page.locator('#detail .account').textContent(),'Личный');
 await page.evaluate(()=>window.switchMode(true));
 await page.fill('#search','Steam');
 assert.equal(await page.locator('#options .service').count(),2);
 assert.equal(await page.locator('#options .avatar').count(),1);
 await page.keyboard.press('Enter');
 assert.deepEqual(await pixel('.picker header canvas'),[0,255,0,255]);
 await page.evaluate(()=>window.switchMode(false));
 await act('edit');
 await page.setInputFiles('#avatar-file',await makeImage('image/jpeg','#ff0000'));
 await page.waitForSelector('#edit .primary:enabled');
 assert.ok((await pixel('.avatar-editor canvas'))[0]>240);
 await page.setInputFiles('#avatar-file',await makeImage('image/webp','#0000ff'));
 await page.waitForSelector('#edit .primary:enabled');
 assert.ok((await pixel('.avatar-editor canvas'))[2]>240);
 await page.setInputFiles('#avatar-file',{...png,buffer:Buffer.alloc(4*1024*1024+1)});
 await page.waitForSelector('.avatar-error:not(:empty)');
 assert.ok((await pixel('.avatar-editor canvas'))[2]>240);
 await act('removeAvatar');await page.click('#edit .primary');
 await page.waitForSelector('dialog',{state:'hidden'});
 assert.equal(await page.locator('#home .avatar').count(),0);
 assert.equal(await page.evaluate(()=>window.lastAvatarLength),0);
 // A slow decode must never apply to a different editor opened after dismissal.
 await page.evaluate(()=>{
  const decode=window.createImageBitmap.bind(window);
  window.createImageBitmap=async (...args)=>{
   const bitmap=await decode(...args);
   await new Promise(resolve=>{window.finishDecode=resolve;});
   window.createImageBitmap=decode;
   return bitmap;
  };
 });
 await act('edit');await page.setInputFiles('#avatar-file',png);
 await page.waitForFunction(()=>typeof window.finishDecode==='function');
 assert.equal(await page.isDisabled('#edit .primary'),true);
 await act('dismiss');await act('add');
 await page.evaluate(()=>window.finishDecode());
 assert.equal(await page.locator('.avatar-editor canvas').count(),0);
 assert.equal(await page.isEnabled('#edit .primary'),true);
 await act('dismiss');
 console.log('per-account PNG/JPEG/WebP icons, fitting, invalid input, quick view and removal OK');
 await open('notes');
 await page.locator('.service').last().click();
 assert.equal(await page.locator('#detail h2').textContent(),'Steam · 6');
 await act('edit');await page.waitForSelector('textarea',{state:'attached'});
 assert.equal(await page.isVisible('textarea'),false);
 await page.click('#edit .primary');
 await page.waitForSelector('dialog',{state:'hidden'});
 await act('reveal');await page.waitForSelector('.exposed');
 assert.equal(await page.locator('.exposed').textContent(),'hello\r\nworld');
 console.log('duplicate name and exact multiline preservation OK');
 await act('edit');await page.waitForSelector('.field-value',{state:'attached'});
 await page.evaluate(()=>window.receive({event:'locked'}));
 assert.equal(await page.locator('.field-value').count(),0);
 assert.deepEqual(errors,[]);
 console.log('lock event and page errors OK');
 } finally { await browser.close(); }
})();

// Run from the repository root with playwright, gifenc, pngjs and qrcode.
// All accounts below and in fixture.js are fictitious. No network is used.
// node tests/ui/demos.cjs [--en | --lang=en] [--master-only]
// Without a language flag only the original Russian media are generated.
const {chromium} = require('playwright');
const {GIFEncoder, quantize, applyPalette} = require('gifenc');
const {PNG} = require('pngjs');
const qr = require('qrcode');
const fs = require('node:fs');
const {pathToFileURL} = require('node:url');
const path = require('node:path');
const translateDemo = require('./demo-en.cjs');
const en = process.argv.includes('--en') || process.argv.includes('--lang=en');
const asset = (name,extension) => path.join('docs',name+(en?'-en':'')+'.'+extension);
async function screenshot(page,options) {
 if(en){
   // Check both the source UI and the outer stage of each frame. Also check
   // input values and placeholders, which are missing from innerText.
   const misses=await page.evaluate(()=>{
     const strings=document.body.innerText.split('\n');
     for(const el of document.querySelectorAll('input,textarea,[title],[aria-label],[alt],[placeholder]')){
       if(!el.getClientRects().length || getComputedStyle(el).visibility!=='visible')continue;
       strings.push(el.value,el.placeholder,el.title,el.getAttribute('aria-label'),el.getAttribute('alt'));
     }
     return Array.from(new Set(strings.filter(s=>/\p{Script=Cyrillic}/u.test(s))));
   });
   if(misses.length)throw new Error('Untranslated demo content: '+JSON.stringify(misses));
 }
 return page.screenshot(options);
}
const demo = 'velin:1:192.0.2.1:ABCDEFGHIJKLMNOPQRSTUVWXYZ';
function demoCode(text) {
 const matrix = qr.create(text).modules;
 return Array.from({length:matrix.size+8},(_,y)=>Array.from({length:matrix.size+8},(_,x)=>
   x>=4&&y>=4&&x<matrix.size+4&&y<matrix.size+4&&matrix.get(y-4,x-4)?1:0).join(''));
}
const pixels = demoCode(demo);
const unlock = demoCode(demo.replace('velin:1:', 'velin:unlock:1:'));
const bg = `
  html,body {margin:0;height:100%;overflow:hidden;color:#f5fbff;font-family:"Segoe UI Variable Text","Segoe UI",sans-serif}
  body{background:radial-gradient(ellipse at 86% 0%,#146b7d,transparent 58%),radial-gradient(ellipse at 0% 115%,#463892,transparent 65%),#0c1126}
  .wave{position:absolute;width:136%;height:130%;border-radius:49%;left:-24%;top:63%;transform:rotate(-13deg);box-shadow:inset 0 2px 2px #c6ffff44,inset 0 15px 40px #8588ff55;background:linear-gradient(180deg,#5b81eb33,transparent 29%);}
  .wave.second{left:-14%;top:71%;transform:rotate(-17deg);box-shadow:inset 0 2px 2px #b4eaff60,inset 0 25px 48px #52fff933;}
  .panel{position:absolute;border-radius:22px;border:1px solid #d5faff45;box-shadow:0 12px 55px #070d27a6;overflow:hidden}
  .copy{position:absolute;left:5.7%;top:50%;transform:translateY(-50%);width:38%}
  h1{font-size:45px;line-height:1.04;letter-spacing:-.04em;margin:19px 0 23px;font-weight:650;}
  p{font-size:21px;line-height:1.4;margin:0;color:#d4dff8;max-width:330px}
  .label{font-weight:600;letter-spacing:.015em;font-size:19px;color:#8ef6e6;}
  em{color:#8df9ee;font-style:normal}
`;
const delay = ms => new Promise(resolve=>setTimeout(resolve,ms));
// One palette prevents flicker while the tips change. Leave unchanged pixels
// transparent over the previous frame, especially during the small icon pops.
function saveMaster(frames) {
 const gif=GIFEncoder();
 const {width,height}=frames[0];
 const size=width*height;
 const pixels=Buffer.concat(frames.map(frame=>frame.data));
 const palette=quantize(pixels,255);
 const indexed=applyPalette(pixels,palette);
 const transparentIndex=palette.length;
 palette.push([0,0,0]);
 let previous;
 for(let i=0;i<frames.length;i++){
   const current=Buffer.from(indexed.buffer,indexed.byteOffset+i*size,size);
   let delay=frames[i].delay;
   while(i+1<frames.length && current.equals(indexed.subarray((i+1)*size,(i+2)*size))){
     delay+=frames[++i].delay;
   }
   const delta=Uint8Array.from(current);
   if(previous){
     for(let j=0;j<size;j++)if(current[j]===previous[j])delta[j]=transparentIndex;
   }
   gif.writeFrame(delta,width,height,{
     delay,dispose:1,palette:previous?null:palette,transparent:!!previous,transparentIndex
   });
   previous=current;
 }
 gif.finish();
 fs.writeFileSync(asset('master','gif'),gif.bytes());
}

async function recordMaster(create) {
 const height=await create.evaluate(async()=>{
   await document.fonts.ready;
   document.activeElement.blur();
   const toggle=document.querySelector('#password-advice-toggle');
   const finish=()=>document.getAnimations().forEach(animation=>animation.finish());
   toggle.click();
   finish();
   const height=Math.ceil(document.querySelector('.auth').getBoundingClientRect().height);
   toggle.click();
   finish();
   return height;
 });
 await create.setViewportSize({width:438,height});
 const frames=[];
 const capture=async delay=>{
   const fits=await create.locator('#app').evaluate(el=>el.scrollHeight<=el.clientHeight&&el.scrollWidth<=el.clientWidth);
   if(!fits)throw new Error('Vault setup would be cropped in master.gif');
   frames.push({...PNG.sync.read(await screenshot(create)),delay});
 };
 // Trigger the real event handlers and pause the animations in the same task.
 // Seeking CSS time makes recording independent of screenshot/encoder speed.
 const step=async(action,hold,samples=0)=>{
   const animations=await create.evaluateHandle(({click,field,value})=>{
     if(click)document.querySelector(click).click();
     if(field){
       const input=document.querySelector(field);
       input.value=value;
       input.dispatchEvent(new Event('input',{bubbles:true}));
     }
     const active=document.getAnimations();
     for(const animation of active){
       animation.pause();
       animation.currentTime=0;
     }
     return active;
   },action);
   if(samples){
     const duration=await animations.evaluate(list=>Math.max(...list.map(a=>a.effect.getComputedTiming().endTime)));
     if(!(duration>1 && Number.isFinite(duration)))throw new Error('Expected CSS motion for '+JSON.stringify(action));
     for(let i=0;i<samples;i++){
       // The grid expands fastest at the start. Sample more densely there.
       const fraction=(i+1)/(samples+1);
       const time=duration*(action.field?fraction:fraction**1.5);
       await animations.evaluate((list,t)=>list.forEach(a=>{a.currentTime=t;}),time);
       await capture(30);
     }
   }
   await animations.evaluate(list=>list.forEach(a=>a.finish()));
   await animations.dispose();
   await capture(hold);
 };
 const toggle={click:'#password-advice-toggle'};
 const eye='#master + [data-act="eye"]';
 const example=en?'Mint!Lark?Rose7':'Мост!Лиса?Роза7';
 await capture(1500);
 await step(toggle,1400,8);
 await step({click:eye,field:'#master',value:en?'aaa1234':'ааа1234'},1600,6);
 for(const n of [4,9,14,15]){
   await step({field:'#master',value:example.slice(0,n)},n===15?1700:240,n===4||n===15?6:0);
 }
 await create.locator(eye).evaluate(button=>button.click());
 await step(toggle,900,8);
 for(const n of [4,9,14,15]){
   await step({field:'#confirm',value:example.slice(0,n)},n===15?1950:220);
 }
 saveMaster(frames);
}
(async()=>{
 const browser=await chromium.launch({channel:'chromium',headless:true,timeout:120000});
 try {
 const app = async (mode,width,height,reducedMotion='reduce')=>{
   const p=await browser.newPage({viewport:{width,height},reducedMotion,locale:en?'en-US':'ru-RU'});
   p.setDefaultTimeout(60000);
   await p.addInitScript({path:path.resolve(__dirname,'fixture.js')});
   await p.addInitScript(({pixels,demo,unlock})=>{
     window.scan=demo;
     const waitForUi=()=> {
       const orig=window.receive;
       window.receive=msg=>{
         if (msg.data?.entries?.[0]?.name==='Steam') {
           msg.data.entries[0].account='Личный';
           msg.data.entries.splice(1,0,{...msg.data.entries[0],id:'steam-alt',account:'Рабочий'});
         }
         if(location.hash==='#locked' && msg.data?.exists) msg.data.phone=true;
         if(msg.data?.qr)msg.data=msg.data.remaining?
           {address:'192.0.2.1',addresses:['192.0.2.1'],remaining:90,qr:unlock}:
           {code:'ABCDE-FGHIJ-KLMNO-PQRST-UVWXY-Z',address:'192.0.2.1',expiresIn:300,qr:pixels};
         if(msg.data?.sync?.mode==='lan')msg.data.sync.url='192.0.2.1';
         if(msg.data?.sync?.mode==='host'){msg.data.sync.url='192.0.2.1';msg.data.sync.addresses=['192.0.2.1'];msg.data.sync.devices=[]}
         if(msg.data?.rows)msg.data={skipped:0,rows:['Google','Steam','GitHub','Spotify'].map((name,index)=>({name,index,login:'alex',url:name.toLowerCase()+'.com',duplicate:!index}))};
         orig(msg);
       };
     };
     window.addEventListener('DOMContentLoaded',waitForUi);
   },{pixels,demo,unlock});
   await p.goto(pathToFileURL(path.resolve('ui/index.html')).href+'#'+mode);
   await delay(350);
   if(en)await p.evaluate(translateDemo);
   return p;
 };
 const act=(p,a)=>p.locator('[data-act="'+a+'"]').first().click();
 const layout=async (width,height,content)=>{
   const p=await browser.newPage({viewport:{width,height}});
   await p.setContent('<style>'+bg+'</style><div class="wave"></div><div class="wave second"></div>'+content);
   return p;
 };
 const setImage=async (page,sel,src)=>page.evaluate(async ({sel,base64})=>{
   const img=document.querySelector(sel);
   img.src='data:image/png;base64,'+base64;
   await img.decode();
 },{sel,base64:src.toString('base64')});
 function film(stage,name){
   const gif=GIFEncoder();
   return {
     async frame(ms){
       const {data,width,height}=PNG.sync.read(await screenshot(stage));
       const palette=quantize(data,256,{format:'rgb565'});
       gif.writeFrame(applyPalette(data,palette),width,height,{palette,delay:ms});
     },
     finish(){
       gif.finish();
       fs.writeFileSync(asset(name,'gif'),gif.bytes());
     }
   };
 }
 // Pass --master-only to update just the create-vault walkthrough.
 const create=await app('new',438,880,'no-preference');
 await recordMaster(create);
 await create.close();
 if(process.argv.includes('--master-only'))return;
 const home=await app('normal',980,690);
 const hero=await layout(1560,540,`
   <style>.copy{left:6%;width:48%} .title{display:flex;align-items:center;font-size:119px;font-weight:650;letter-spacing:-6px;gap:23px;margin-left:-7px}
     .title img{width:128px;border-radius:30px}
     h1{font-size:48px;line-height:1.12;margin:26px 0 0 0;letter-spacing:-1.6px}
     .panel{right:-2%;top:12%;width:53%;transform:rotate(-4deg);border-radius:31px}
   </style>
   <div class="copy"><div class="title"><img id="icon">Velin</div><h1>Ваши пароли<br><em>на ваших устройствах</em></h1></div>
   <img id="desktop" class="panel">
   `);
 await setImage(hero,'#icon',fs.readFileSync('assets/icon.png'));
 const vault=await screenshot(home);
 await setImage(hero,'#desktop',vault);
 if(en)await hero.locator('h1').evaluate(el=>el.innerHTML='Your passwords<br><em>on your devices</em>');
 await screenshot(hero,{path:asset('banner','png')});
 fs.writeFileSync(asset('vault','png'),vault);
 await hero.close();
 const pc=await app('locked',438,620);
 const approvalHeight=en?854:740;
 const mobile=await app('android-client',382,approvalHeight);
 await act(pc,'beginPhone');
 await pc.waitForSelector('#phone-code canvas');
 await mobile.waitForSelector('#sync:enabled');
 await act(mobile,'settings');
 await act(mobile,'enableDevice');
 await mobile.waitForSelector('[data-act=approveDesktop]');
 await mobile.hover('[data-act=approveDesktop]');
 const approval=await layout(930,approvalHeight+42,`<img id="pc" class="panel" style="left:36px;top:${(approvalHeight-580)/2}px">
   <img id="mobile" class="panel" style="right:36px;top:20px;border-radius:28px">`);
 await setImage(approval,'#pc',await screenshot(pc));
 await setImage(approval,'#mobile',await screenshot(mobile));
 await screenshot(approval,{path:asset('approval','png')});
 await Promise.all([pc.close(), mobile.close(), approval.close()]);
 const english={
   'Быстрая вставка':'Quick fill',
   'Откройте<br>Velin':'Open Velin',
   'Сначала поставьте курсор в нужное поле.':'Place the cursor in the destination field.',
   'Найдите<br>сервис':'Find a service',
   'Начните вводить название.':'Start typing the service name.',
   'Выберите<br>поле':'Pick a field',
   'Откройте список полей сервиса.':'Open the list of fields for this account.',
   'Перейдите к паролю.':'Select the password.',
   'Вставьте<br><em>пароль</em>':'Fill in the<br><em>password</em>',
   'Проверьте окно получателя. Velin введёт только выбранное значение.':'Check the destination. Velin types only the field you selected.',
   'Импорт из CSV':'Import passwords from CSV',
   'Откройте CSV':'Open a CSV',
   'Экспортируйте файл из браузера и выберите его в Velin.':'Export passwords from your browser and open the file in Velin.',
   'Проверьте список':'Review the list',
   'Совпадения отмечены. Пароли в списке скрыты.':'Velin marks duplicates and hides passwords.',
   'Можно сразу всё':'Select all',
   'Одна отметка выбирает все новые записи.':'One click selects all new accounts.',
   'Или только нужное':'Or pick a few',
   'Снимите отметку с лишней записи.':'Uncheck any account you want to skip.',
   'Сохраните выбор':'Import',
   'Проверьте импорт и удалите открытый CSV.':'Verify the imported entries and delete the plaintext CSV.'
 };
 const tr=s=>en?english[s]:s;
 const quick=await app('quick',480,510);
 const stage=await layout(980,570,`<img class="panel" style="right:4%;top:29px;">
  <div class="copy"><div class="label">Быстрая вставка</div><h1></h1><p></p></div>`);
 await stage.locator('.label').evaluate((el,t)=>el.textContent=t,tr('Быстрая вставка'));
 const flow=film(stage,'quick');
 const shot=async(title,note,duration)=>{
   await delay(150);
   await stage.evaluate(({title,note})=>{
     document.querySelector('h1').innerHTML=title;
     document.querySelector('p').textContent=note;
   },{title:tr(title),note:tr(note)});
   await setImage(stage,'img',await screenshot(quick));
   await flow.frame(duration);
 };
 await shot('Откройте<br>Velin','Сначала поставьте курсор в нужное поле.',1800);
 for(const s of ['S','St','Ste','Stea','Steam']){
   await quick.fill('#search',s);
   await shot('Найдите<br>сервис','Начните вводить название.',s==='Steam'?1050:140);
 }
 await quick.keyboard.press('Enter');
 await shot('Выберите<br>поле','Откройте список полей сервиса.',1300);
 await quick.keyboard.press('ArrowDown');
 await shot('Выберите<br>поле','Перейдите к паролю.',1100);
 await shot('Вставьте<br><em>пароль</em>','Проверьте окно получателя. Velin введёт только выбранное значение.',2100);
 flow.finish();
 await quick.close();
 await stage.close();
 // Fit both Settings and the vault itself instead of cropping the desktop
 // to the middle of the window after pairing completes.
 const pairHeight=814;
 await home.setViewportSize({width:542,height:pairHeight});
 const sync=await layout(980,pairHeight+36,`<img id="host" class="panel" style="left:19px;top:17px;width:542px"><img id="phone" class="panel" style="right:23px;top:17px;width:360px;border-radius:32px">`);
 const phone=await app('android-new',360,pairHeight);
 const pairing=film(sync,'pair');
 const snap=async ms=>{
   await delay(340);
   await setImage(sync,'#host',await screenshot(home));
   await setImage(sync,'#phone',await screenshot(phone));
   await pairing.frame(ms);
 };
 await act(home,'settings');await snap(1400);
 await act(home,'hostLan');await act(phone,'joinLan');await snap(1800);
 await act(home,'pairCode');await home.waitForSelector('canvas');await snap(2100);
 await act(phone,'scanQr');await snap(1300);
 for(const n of [3,7,12,16]){
   await phone.fill('#master','a'.repeat(n));await snap(n===16?1100:160);
 }
 await phone.click('#auth button[type=submit]');
 await home.keyboard.press('Escape');
 await phone.waitForSelector('#skip-device-offer');
 await snap(2300);
 await phone.click('.device-offer .actions .soft');
 await phone.mouse.move(0,0);
 await home.locator('.service').first().click();
 await snap(1900);
 pairing.finish();
 await Promise.all([home.close(),phone.close(),sync.close()]);
 const importer=await app('normal',980,690);
 const csv=await layout(980,695,`<img class="panel" style="right:17px;top:15px;width:577px;">
  <div class="copy" style="width:294px;left:4.7%"><div class="label">Импорт из CSV</div><h1 style="font-size:39px"></h1><p></p></div>`);
 await csv.locator('.label').evaluate((el,t)=>el.textContent=t,tr('Импорт из CSV'));
 const imp=film(csv,'import');
 const record=async(title,note,ms)=>{
   await delay(280);
   await csv.locator('h1').evaluate((el,t)=>el.textContent=t,tr(title));
   await csv.locator('p').evaluate((el,t)=>el.textContent=t,tr(note));
   await setImage(csv,'img',await screenshot(importer,{clip:{x:190,y:12,width:600,height:666}}));
   await imp.frame(ms);
 };
 await act(importer,'settings');await act(importer,'import');
 await record('Откройте CSV','Экспортируйте файл из браузера и выберите его в Velin.',1900);
 await importer.setInputFiles('#csv-file',{name:'example.csv',mimeType:'text/csv',buffer:Buffer.from('fixture')});
 await importer.waitForSelector('.csv-row');
 await record('Проверьте список','Совпадения отмечены. Пароли в списке скрыты.',1500);
 await importer.click('#preview .all');await record('Можно сразу всё','Одна отметка выбирает все новые записи.',1400);
 await importer.click('[data-row="3"]');await record('Или только нужное','Снимите отметку с лишней записи.',1500);
 await importer.hover('#preview .primary');await record('Сохраните выбор','Проверьте импорт и удалите открытый CSV.',2100);
 imp.finish();
 await importer.close();
 await csv.close();
 } finally {await browser.close();}
})();

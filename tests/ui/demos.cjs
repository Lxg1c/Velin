// Run from the repository root with playwright, gifenc, pngjs and qrcode.
// All accounts below and in fixture.js are fictitious. No network is used.
const {chromium} = require('playwright');
const {GIFEncoder, quantize, applyPalette} = require('gifenc');
const {PNG} = require('pngjs');
const qr = require('qrcode');
const fs = require('node:fs');
const {pathToFileURL} = require('node:url');
const path = require('node:path');
const demo = 'velin:1:192.0.2.1:ABCDEFGHIJKLMNOPQRSTUVWXYZ';
const matrix = qr.create(demo).modules;
const pixels = Array.from({length:matrix.size+8},(_,y)=>Array.from({length:matrix.size+8},(_,x)=>
  x>=4&&y>=4&&x<matrix.size+4&&y<matrix.size+4&&matrix.get(y-4,x-4)?1:0).join(''));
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
  .keys{display:flex;gap:8px;margin-top:27px}
  kbd{font:600 19px "Segoe UI";background:#cdedff16;border:1px solid #cde9ff3a;box-shadow:inset 0 -3px 0 #11192d40;padding:8px 14px 10px;border-radius:10px}
  kbd.on{background:#96f8ed;color:#0b2533;transform:translateY(2px)}
  em{color:#8df9ee;font-style:normal}
`;
const delay = ms => new Promise(resolve=>setTimeout(resolve,ms));
(async()=>{
 const browser=await chromium.launch({channel:'chromium',headless:true});
 try {
 const app = async (mode,width,height)=>{
   const p=await browser.newPage({viewport:{width,height},reducedMotion:'reduce'});
   await p.addInitScript({path:path.resolve(__dirname,'fixture.js')});
   await p.addInitScript(({pixels,demo})=>{
     window.scan=demo;
     const waitForUi=()=> {
       const orig=window.receive;
       window.receive=msg=>{
         if (msg.data?.entries?.[0]?.name==='Steam') {
           msg.data.entries[0].account='Личный';
           msg.data.entries.splice(1,0,{...msg.data.entries[0],id:'steam-alt',account:'Рабочий'});
         }
         if(msg.data?.qr)msg.data={code:'ABCDE-FGHIJ-KLMNO-PQRST-UVWXY-Z',address:'192.0.2.1',expiresIn:300,qr:pixels};
         if(msg.data?.sync?.mode==='host'){msg.data.sync.url='192.0.2.1';msg.data.sync.addresses=['192.0.2.1'];msg.data.sync.devices=[]}
         if(msg.data?.rows)msg.data={skipped:0,rows:['Google','Steam','GitHub','Spotify'].map((name,index)=>({name,index,login:'alex',url:name.toLowerCase()+'.com',duplicate:!index}))};
         orig(msg);
       };
     };
     window.addEventListener('DOMContentLoaded',waitForUi);
   },{pixels,demo});
   await p.goto(pathToFileURL(path.resolve('ui/index.html')).href+'#'+mode);
   await delay(350);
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
       const {data,width,height}=PNG.sync.read(await stage.screenshot());
       const palette=quantize(data,256,{format:'rgb565'});
       gif.writeFrame(applyPalette(data,palette),width,height,{palette,delay:ms});
     },
     finish(){
       gif.finish();
       fs.writeFileSync('docs/'+name+'.gif',gif.bytes());
     }
   };
 }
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
 await setImage(hero,'#desktop',await home.screenshot());
 await hero.screenshot({path:'docs/banner.png'});
 await home.screenshot({path:'docs/vault.png'});
 const quick=await app('quick',480,510);
 const stage=await layout(980,570,`<img class="panel" style="right:4%;top:29px;">
  <div class="copy"><div class="label">Быстрая вставка</div><h1></h1><p></p><div class="keys"></div></div>`);
 const flow=film(stage,'quick');
 const shot=async(title,note,keys,duration)=>{
   await delay(150);
   await stage.evaluate(({title,note,keys})=>{
     document.querySelector('h1').innerHTML=title;
     document.querySelector('p').textContent=note;
     document.querySelector('.keys').innerHTML=keys.split(' ').map(k=>'<kbd class="on">'+k+'</kbd>').join('');
   },{title,note,keys});
   await setImage(stage,'img',await quick.screenshot());
   await flow.frame(duration);
 };
 await shot('Откройте<br>Velin','Сначала поставьте курсор в нужное поле.','Ctrl Shift Space',1800);
 for(const s of ['S','St','Ste','Stea','Steam']){
   await quick.fill('#search',s);
   await shot('Найдите<br>сервис','Начните вводить название.','Steam',s==='Steam'?1050:140);
 }
 await quick.keyboard.press('Enter');
 await shot('Выберите<br>поле','Откройте список полей сервиса.','Enter',1300);
 await quick.keyboard.press('ArrowDown');
 await shot('Выберите<br>поле','Перейдите к паролю.','↓',1100);
 await shot('Вставьте<br><em>пароль</em>','Проверьте окно получателя. Velin введёт только выбранное значение.','Enter',2100);
 flow.finish();
 const sync=await layout(980,722,`<img id="host" class="panel" style="left:19px;top:17px;width:542px"><img id="phone" class="panel" style="right:23px;top:17px;width:360px;border-radius:32px">`);
 const phone=await app('android-new',360,686);
 const pairing=film(sync,'pair');
 const snap=async ms=>{
   await delay(340);
   await setImage(sync,'#host',await home.screenshot({clip:{x:219,y:2,width:542,height:686}}));
   await setImage(sync,'#phone',await phone.screenshot());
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
 await snap(1900);
 pairing.finish();
 const csv=await layout(980,695,`<img class="panel" style="right:17px;top:15px;width:577px;">
  <div class="copy" style="width:294px;left:4.7%"><div class="label">Импорт из CSV</div><h1 style="font-size:39px"></h1><p></p></div>`);
 const imp=film(csv,'import');
 const record=async(title,note,ms)=>{
   await delay(280);
   await csv.locator('h1').evaluate((el,t)=>el.textContent=t,title);
   await csv.locator('p').evaluate((el,t)=>el.textContent=t,note);
   await setImage(csv,'img',await home.screenshot({clip:{x:190,y:12,width:600,height:666}}));
   await imp.frame(ms);
 };
 await act(home,'settings');await act(home,'import');
 await record('Откройте CSV','Экспортируйте файл из браузера и выберите его в Velin.',1900);
 await home.setInputFiles('#csv-file',{name:'example.csv',mimeType:'text/csv',buffer:Buffer.from('fixture')});
 await home.waitForSelector('.csv-row');
 await record('Проверьте список','Совпадения отмечены. Пароли в списке скрыты.',1500);
 await home.click('#preview .all');await record('Можно сразу всё','Одна отметка выбирает все новые записи.',1400);
 await home.click('[data-row="3"]');await record('Или только нужное','Снимите отметку с лишней записи.',1500);
 await home.hover('#preview .primary');await record('Сохраните выбор','Проверьте импорт и удалите открытый CSV.',2100);
 imp.finish();
 } finally {await browser.close();}
})();

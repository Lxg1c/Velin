(() => {
  const values = {
    '0': { name:'Steam', fields: [['Email','alex@example.com',false],['Пароль','fixture-only',true],['Код восстановления','test',true]] },
    '1': { name:'Google', fields: [['Email','alex@example.com',false],['Пароль','fixture-only',true]] },
    '2': { name:'Discord', fields: [['Логин','Alex',false],['Пароль','fixture-only',true]] },
    '3': { name:'Telegram', fields: [['Номер телефона','123',false],['Пароль','fixture-only',true],['Email','x',false]] },
    '4': { name:'Spotify', fields: [['Email','x',false],['Пароль','fixture-only',true]] },
    '5': { name:'Microsoft', fields: [['Email','x',false],['Пароль','fixture-only',true]] },
    '6': { name:'Netflix', fields: [['Email','x',false],['Пароль','fixture-only',true]] }
  };
  let auth = !location.hash.includes('new') && location.hash !== '#locked';
  let exists = !location.hash.includes('new');
  let sync = location.hash === '#connected' ? {url:'https://cloud.example/velin.bin',login:'alex'} : null;
  let next = 7;
  if(location.hash === '#notes') values['6']={name:'Steam',fields:[['Заметки','hello\r\nworld',true]]};
  const platform = {os: location.hash.includes('android') ? 'android' : 'windows', hotkey:'Ctrl+Shift+Space', quick: location.hash === '#quick'};
  function state() {
    return {exists, unlocked:auth, sync:auth ? sync : null, entries: auth ? Object.entries(values).map(([id,e])=>({id,name:e.name,fields:e.fields.map(([label,_,secret])=>({label,secret}))})) : []};
  }
  window.ipc = {postMessage(raw) {
    const {id,cmd,entry,index,fields,name,hotkey,login,url,indices} = JSON.parse(raw);
    function run() {
      switch (cmd) {
        case 'hotkey': platform.hotkey=hotkey; return platform;
        case 'platform':return platform;
        case 'joinLan': sync={mode:'lan',device:'abcd12345678',url:'192.168.1.23'};exists=auth=true;return state();
        case 'hostLan': sync={mode:'host',device:'123456789ab',devices:['abc1234522'],addresses:['192.168.1.23','192.168.3.2'],url:'192.168.1.23',pairing:false};return state();
        case 'pairCode':sync.pairing=true;return {code:'ABCDEF GHIJKL MNOPQR STUVWX YZ',qr:['101','010','101'],address:'192.168.1.23',expiresIn:300};
        case 'cancelPair':sync.pairing=false;window.cancelPair=true;return null;
        case 'revoke':sync.devices=[];return state();
        case 'scanQr':return window.scan ?? 'velin:1:192.168.1.23:ABCDEFGHIJKLMNOPQRSTUVWXYZ';
        case 'previewCsv':return {rows:[{index:0,name:'Google',login:'admin',url:'https://google.com',duplicate:true},{index:1,name:'Gog',login:'admin',url:'https://gog.com',duplicate:false},{index:2,name:'<img onerror=alert()>',login:'user',url:'https://example.com',duplicate:false}],skipped:2};
        case 'importCsv':window.indices=indices;return state();
        case 'join': sync={url,login};
        case 'create': for(const k of Object.keys(values)) delete values[k];
        case 'unlock':exists=auth=true;return state();
        case 'edit':return {id:entry,name:values[entry].name,fields:values[entry].fields.map(([label,value,secret])=>({label,value,secret}))};
        case 'reveal':return values[entry].fields[index][1];
        case 'generate':return 'test-xyz.123-example';
        case 'save':values[entry ?? String(next++)]={name,fields:fields.map(({label,value,secret})=>[label,value,secret])};return state();
        case 'delete':delete values[entry];return state();
        case 'lock':auth=false;return state();
        case 'connect':sync={url,login};return state();
        case 'disconnect':sync=null;return state();
        case 'insert':window.inserted={entry,index};return null;
        case 'copy':window.copied={entry,index};return null;
        case 'hide':window.hiddenTest=true;return null;
        default:return state();
      }
    }
    const data=run();
    setTimeout(()=>window.receive({id,ok:true,data}), cmd==='sync'?250:25);
  }};
})();

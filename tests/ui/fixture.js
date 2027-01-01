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
  let auth = !location.hash.includes('new') && !location.hash.includes('locked');
  let exists = !location.hash.includes('new');
  let sync = location.hash === '#connected' ? {url:'https://cloud.example/velin.bin',login:'alex'} : null;
  let next = 7;
  if(location.hash === '#notes') values['6']={name:'Steam',fields:[['Заметки','hello\r\nworld',true]]};
  const platform = {os: location.hash.includes('android') ? 'android' : location.hash.includes('macos') ? 'macos' : 'windows', hotkey:'Ctrl+Shift+Space', quick: location.hash === '#quick'};
  window.switchMode = quick => {
    platform.quick = quick;
    window.receive({event:quick ? 'quick' : 'normal'});
  };
  // Test values only. Keep counters but never retain a submitted passphrase.
  const authMock = window.authMock = {creates:0, resizes:[], guides:[], enrollments:0, dismissals:0};
  let enabled = location.hash.includes('enrolled');
  authMock.prompts = 0;
  authMock.fail = location.hash.includes('cancel-auth') ? 'unlockDevice' : null;
  const updates = {version:'0.1.11',automatic:true,checked:1700000000,ready:null};
  let offerDismissed = false;
  let tokenEnabled = false;
  let idleMinutes = 5;
  let phoneId = null;
  let polls = 0;
  if(location.hash==='#android-client') sync={mode:'lan',url:'192.168.1.23',device:'abc1234522'};
  function state() {
    return {exists, unlocked:auth, idleMinutes, phone:!!phoneId,phoneId:auth?phoneId:null,sync:auth ? sync : null, entries: auth ? Object.entries(values).map(([id,e])=>({id,name:e.name,account:e.account,avatar:e.avatar,fields:e.fields.map(([label,_,secret])=>({label,secret}))})) : []};
  }
  window.ipc = {postMessage(raw) {
    const message = JSON.parse(raw);
    const {id,cmd,entry,index,fields,name,account,avatar,hotkey,login,url,indices,master,mode,height} = message;
    if(cmd==='unlockDevice') authMock.prompts++;
    if (cmd === authMock.fail) {
      setTimeout(()=>window.receive({id,ok:false,error:'Test cancellation'}),25);
      return;
    }
    function run() {
      switch (cmd) {
        case 'passwordGuide':
          // A guide can be opened by identifier alone. Reject any other data.
          if (Object.keys(message).sort().join()!=='cmd,guide,id' || !['owasp','itu'].includes(message.guide))
            throw new Error('Unexpected password guide request');
          authMock.guides.push(message.guide);
          return null;
        case 'resize': authMock.resizes.push({mode,height});return null;
        case 'deviceStatus': return {available:!location.hash.includes('unavailable'),enabled,offerDismissed,
          autoUnlock:!location.hash.includes('manual'),tokenAvailable:true,tokenEnabled,persistent:platform.os!=='macos'};
        case 'updateStatus': authMock.updateReads=(authMock.updateReads||0)+1;return {...updates};
        case 'checkUpdate': updates.ready='0.1.12';return {...updates};
        case 'setAutoUpdate':
          if(!auth || typeof message.enabled!=='boolean')throw new Error('Bad preference');
          updates.automatic=authMock.automatic=message.enabled;return {...updates};
        case 'installUpdate':
          if(!auth || !updates.ready || message.version!==updates.ready || Object.keys(message).sort().join()!=='cmd,id,version')
            throw new Error('Bad update request');
          authMock.install=message.version;return null;
        case 'dismissDeviceOffer':
          if (!auth || platform.os!=='android' || Object.keys(message).sort().join()!=='cmd,id') throw new Error('Invalid dismissal');
          authMock.dismissals++;
          offerDismissed=true;return null;
        case 'setIdle':idleMinutes=message.minutes;return {idleMinutes};
        case 'autofillStatus':return {available:true,enabled:!!authMock.autofill};
        case 'enableAutofill':authMock.autofill=true;return true;
        case 'enableToken':
          if(!master || ![1,2].includes(message.slot)) throw new Error('Missing token setup');
          tokenEnabled=true;return null;
        case 'disableToken':tokenEnabled=false;return null;
        case 'unlockToken':auth=tokenEnabled;return state();
        case 'enableDevice':
          if(platform.os!=='android' && !master) throw new Error('No enrollment password');
          authMock.enrollments++;
          enabled=true;return null;
        case 'disableDevice': enabled=false;offerDismissed=true;return null;
        case 'approveDesktop': authMock.approved=enabled && auth;return null;
        case 'unlockDevice':auth=enabled;return state();
        case 'enablePhone':phoneId=JSON.parse(raw).device;return state();
        case 'disablePhone':phoneId=null;return state();
        case 'beginPhone':
          polls=0;
          return {address:'192.168.1.23',addresses:['192.168.1.23'],qr:['101','010','101'],remaining:30};
        case 'pollPhone':
          if(!window.allowPhone || ++polls<2)return null;
          auth=true;return state();
        case 'cancelPhone':authMock.cancelled=true;return null;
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
        case 'create':
          authMock.creates++;
          authMock.masterLength = Array.from(master).length;
          for(const k of Object.keys(values)) delete values[k];
          exists=auth=true;return state();
        case 'join':
          sync={url,login};
          for(const k of Object.keys(values)) delete values[k];
          exists=auth=true;return state();
        case 'unlock':exists=auth=true;return state();
        case 'edit':return {id:entry,name:values[entry].name,account:values[entry].account,avatar:values[entry].avatar,fields:values[entry].fields.map(([label,value,secret])=>({label,value,secret}))};
        case 'reveal':return values[entry].fields[index][1];
        case 'generate':return 'test-xyz.123-example';
        case 'save':
          window.lastAvatarLength=avatar?.length || 0;
          values[entry ?? String(next++)]={name,account,avatar,fields:fields.map(({label,value,secret})=>[label,value,secret])};
          return state();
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
    const reply=()=>window.receive({id,ok:true,data});
    setTimeout(reply, cmd==='sync'?250:25);
  }};
})();

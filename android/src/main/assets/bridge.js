// Prepended only to the Android copy of app.js. The first state queries can
// arrive before onPageFinished has transferred the origin-bound message port.
'use strict';
(() => {
  let channel;
  const queue = [];
  window.Velin = Object.freeze({
    postMessage(text) {
      if (channel) channel.postMessage(text);
      else queue.push(text);
    }
  });
  function connect(event) {
    if (event.data !== 'velin' || event.ports.length !== 1) return;
    window.removeEventListener('message', connect);
    channel = event.ports[0];
    channel.onmessage = ({ data }) => window.receive(JSON.parse(data));
    for (const text of queue.splice(0)) channel.postMessage(text);
  }
  window.addEventListener('message', connect);
})();


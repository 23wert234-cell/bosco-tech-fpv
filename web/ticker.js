// Keeps the time for a hidden page (tick_hidden in platform.js): the timers of a
// worker are not slowed down there. It is told the milliseconds, 0 to stop.
let timer = 0;
onmessage = e => { clearInterval(timer); if (e.data) timer = setInterval(() => postMessage(0), e.data); };

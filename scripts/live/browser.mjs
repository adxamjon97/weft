// A real browser for test.mjs: { js, key, mouse, resize, open, shot, errors, close }.
// Chrome speaks its own protocol; Firefox (geckodriver) and WebKit (WebKitWebDriver) speak WebDriver.
import { spawn } from 'node:child_process';
import { mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import assert from 'node:assert/strict';

/// Starts a program; `ready` finds in what it writes that it is up.
function start(program, args, ready) {
  const child = spawn(program, args);
  const up = new Promise((ok, no) => {
    let text = '';
    const read = d => {
      text += d;
      const m = ready.exec(text);
      if (m) ok(m[1]);
    };
    child.on('error', no);
    child.stderr.on('data', read);
    child.stdout.on('data', read);
    setTimeout(() => no(new Error(program + ' did not start: ' + text)), 20000).unref();
  });
  const stop = async () => {
    const gone = new Promise(r => child.on('exit', r));
    child.kill();
    await gone;
  };
  return { up, stop };
}

async function chrome(program) {
  const profile = mkdtempSync(join(tmpdir(), 'weft-live-'));
  const { up, stop } = start(program, [
    '--headless=new', '--no-sandbox', '--disable-gpu', '--remote-debugging-port=0', '--no-first-run',
    `--user-data-dir=${profile}`, 'about:blank',
  ], /DevTools listening on ws:\/\/[^:]+:(\d+)/);
  const close = async () => {
    await stop();
    try {
      rmSync(profile, { recursive: true, force: true, maxRetries: 5 });
    } catch {
      // Helpers of the browser may still write there; it is a temporary folder.
    }
  };
  try {
    const tabs = await (await fetch(`http://127.0.0.1:${await up}/json`)).json();
    const ws = new WebSocket(tabs.find(t => t.type === 'page').webSocketDebuggerUrl);
    await new Promise(r => ws.onopen = r);
    let last = 0;
    const waits = new Map(), errors = [];
    ws.onmessage = m => {
      const d = JSON.parse(m.data);
      if (d.id) waits.get(d.id)(d);
      if (d.method === 'Runtime.exceptionThrown') errors.push(d.params.exceptionDetails.exception?.description);
    };
    let held = false;
    const send = (method, params = {}) => new Promise(r => {
      waits.set(++last, r);
      ws.send(JSON.stringify({ id: last, method, params }));
    });
    await send('Runtime.enable');
    await send('Page.enable');
    const codes = { Tab: 9, Enter: 13, Escape: 27, ' ': 32, ArrowRight: 39, ArrowDown: 40, F5: 116 };
    return {
      close,
      errors: async () => errors,
      resize: (width, height) =>
        send('Emulation.setDeviceMetricsOverride', { width, height, deviceScaleFactor: 1, mobile: false }),
      open: url => send('Page.navigate', { url }),
      shot: async () => (await send('Page.captureScreenshot')).result.data,
      js: async code => {
        const { result } = await send('Runtime.evaluate', { expression: code, returnByValue: true });
        assert(!result.exceptionDetails, code + ': ' + JSON.stringify(result.exceptionDetails));
        return result.result.value;
      },
      key: async (key, { mods = 0, code = key === ' ' ? 'Space' : key, text } = {}) => {
        const all = { key, code, modifiers: mods, windowsVirtualKeyCode: codes[key] || key.toUpperCase().charCodeAt(0) };
        if (key === 'Enter') text = '\r';
        if (key === ' ') text = ' ';
        await send('Input.dispatchKeyEvent', { type: text ? 'keyDown' : 'rawKeyDown', text, ...all });
        await send('Input.dispatchKeyEvent', { type: 'keyUp', ...all });
      },
      mouse: (type, p) => {
        if (type !== 'mouseMoved') held = type === 'mousePressed';
        const button = held || type === 'mouseReleased' ? 'left' : 'none';
        return send('Input.dispatchMouseEvent', { type, ...p, button, buttons: held ? 1 : 0, clickCount: 1 });
      },
    };
  } catch (e) {
    await close();
    throw e;
  }
}

async function webdriver(program, capabilities) {
  const port = 20000 + process.pid % 20000;
  const { up, stop } = start(program, [`--port=${port}`], /x^/);
  up.catch(() => {}); // asked with /status instead
  let session = '';
  const call = async (method, path, body) => {
    const r = await fetch(`http://127.0.0.1:${port}${session}${path}`, {
      method,
      headers: { 'content-type': 'application/json' },
      body: body && JSON.stringify(body),
    });
    const { value } = await r.json();
    assert(!value?.error, `${path}: ${value?.message}`);
    return value;
  };
  const close = async () => {
    if (session) await call('DELETE', '').catch(() => {});
    await stop();
  };
  try {
    for (let i = 0; ; i++) {
      const at = await fetch(`http://127.0.0.1:${port}/status`).catch(e => i > 100 && Promise.reject(e));
      if (at) break;
      await new Promise(r => setTimeout(r, 100));
    }
    session = '/session/' + (await call('POST', '/session', { capabilities: { alwaysMatch: capabilities } })).sessionId;
    // Firefox runs scripts beside the page, so the page itself is asked.
    const js = code => call('POST', '/execute/sync', { script: 'return (window.wrappedJSObject || window).eval(arguments[0])', args: [code] });
    const act = action => call('POST', '/actions', { actions: [action] });
    const names = {
      Home: '\uE011', Tab: '\uE004', Enter: '\uE007', Escape: '\uE00C', ArrowRight: '\uE014', ArrowDown: '\uE015',
      F5: '\uE035',
    };
    return {
      close,
      js,
      errors: () => js('window._errors'),
      shot: () => call('GET', '/screenshot'),
      resize: async (w, h) => {
        await call('POST', '/window/rect', { width: w, height: h });
        const [dw, dh] = await js(`[${w}-innerWidth,${h}-innerHeight]`);
        await call('POST', '/window/rect', { width: w + dw, height: h + dh });
      },
      open: async url => {
        await call('POST', '/url', { url });
        await js('window._errors=[];addEventListener("error",e=>_errors.push(e.message))');
      },
      key: async (key, { mods = 0, code = '' } = {}) => {
        // These browsers know no other layouts here: the letter of the key itself.
        const value = names[key] || (/^Key/.test(code) ? code[3].toLowerCase() : key);
        const held = [mods & 8 && '\uE008', mods & 2 && '\uE009'].filter(Boolean);
        const down = value => ({ type: 'keyDown', value }), up = value => ({ type: 'keyUp', value });
        await act({ type: 'key', id: 'keys', actions: [...held.map(down), down(value), up(value), ...held.map(up)] });
      },
      mouse: async (type, { x, y, modifiers = 0 }) => {
        const shift = type => modifiers & 8 && act({ type: 'key', id: 'keys', actions: [{ type, value: '\uE008' }] });
        const move = { type: 'pointerMove', duration: 0, x: Math.round(x), y: Math.round(y) };
        const press = { mousePressed: 'pointerDown', mouseReleased: 'pointerUp' }[type];
        await shift('keyDown');
        await act({ type: 'pointer', id: 'mouse', actions: press ? [move, { type: press, button: 0 }] : [move] });
        await shift('keyUp');
      },
    };
  } catch (e) {
    await close();
    throw e;
  }
}

/// `program`: chrome, geckodriver (FIREFOX: the browser) or WebKitWebDriver (MINIBROWSER; needs a display).
export function launch(program) {
  if (program.endsWith('geckodriver'))
    return webdriver(program, {
      'moz:firefoxOptions': { args: ['-headless'], ...(process.env.FIREFOX && { binary: process.env.FIREFOX }) },
    });
  if (program.endsWith('WebKitWebDriver')) {
    const binary = process.env.MINIBROWSER || '/usr/lib/x86_64-linux-gnu/webkit2gtk-4.1/MiniBrowser';
    return webdriver(program, { 'webkitgtk:browserOptions': { binary, args: ['--automation'] } });
  }
  return chrome(program);
}

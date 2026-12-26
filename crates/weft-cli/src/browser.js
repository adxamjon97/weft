// The page around a program built with `weft build --browser`: passes it events and shows its
// picture. The other side is crates/weft-runtime/src/browser.rs.
"use strict";
(async () => {
  const canvas = document.getElementById('window'), screen = canvas.getContext('2d', { alpha: false });
  // Text is typed here, so input methods and the keyboard of a phone work. It stands at the caret.
  const typed = document.createElement('textarea');
  typed.setAttribute('autocapitalize', 'off');
  typed.setAttribute('autocomplete', 'off');
  typed.spellcheck = false;
  typed.tabIndex = -1;
  typed.ariaHidden = 'true';
  const utf8 = new TextEncoder(), text8 = new TextDecoder();
  let app, dead = false, asked = 0, timer = 0, composing = false;

  const read = (at, len) => text8.decode(new Uint8Array(app.memory.buffer, at, len));
  /// Hands the program its input, in parts; answers how long it is.
  const give = (...parts) => {
    const len = parts.reduce((n, p) => n + p.length, 0);
    let at = app.weft_input(len);
    for (const p of parts) { new Uint8Array(app.memory.buffer, at, p.length).set(p); at += p.length; }
    return len;
  };
  const pass = text => give(utf8.encode(text));
  const fail = why => {
    if (dead) return;
    dead = true;
    const p = document.createElement('pre');
    p.textContent = why;
    document.body.replaceChildren(p);
  };
  /// Calls the program; after an error in it nothing more is asked.
  const call = (name, ...args) => {
    if (dead) return 0;
    try { return app[name](...args); } catch (e) { fail(String(e)); return 0; }
  };

  const frame = () => {
    asked = 0;
    const wait = call('weft_frame');
    if (!dead && news !== null) reflect();
    if (!dead && left) settle();
    clearTimeout(timer);
    if (wait === 0) wake();
    else if (wait > 0) timer = setTimeout(wake, wait);
  };
  const wake = () => { if (!asked && !dead) asked = requestAnimationFrame(frame); };

  // ---- The mirror: what the program shows, as invisible elements over the canvas, for screen
  // readers and for the search of the browser.
  const mirror = document.createElement('div');
  mirror.id = 'mirror';
  /// The elements by id, each with what it was made from.
  const shown = new Map();
  /// `left`: the caret has gone, so the keyboard belongs to another element.
  let news = null, focused = '', typing = false, left = false, moving = false;
  const usable = /^(button|checkbox|switch|radio|textbox|combobox|slider)$/;
  /// Puts the focus where the program has it.
  const settle = () => {
    left = false;
    if (typing) return;
    const to = shown.get(focused)?.el ?? canvas;
    moving = true;
    if (document.activeElement !== to) to.focus({ preventScroll: true });
    moving = false;
    typed.ariaHidden = 'true';
  };
  const fill = (el, now, was) => {
    const [id, , role, x, y, w, h, size, state, a, b, c, label, text, note] = now;
    if (now.slice(3, 8).join() !== was.slice(3, 8).join()) {
      // Letters of about the size of the painted ones: the browser marks what it has found.
      const px = { left: x, top: y, width: w, height: h, fontSize: size };
      for (const p in px) el.style[p] = px[p] + 'px';
      el.style.whiteSpace = h > 2 * size ? 'pre-wrap' : 'pre';
    }
    if (role === 'slider') [el.min, el.max, el.value] = [b, c, a];
    else if (text !== (was[13] ?? '')) el.textContent = text;
    if (usable.test(role) && !(state & 2)) el.tabIndex = -1; else el.removeAttribute('tabindex');
    if (role === 'slider') el.disabled = state & 2;
    const is = bit => String((state & bit) > 0), list = 'w' + id.slice(0, id.indexOf('.') + 1);
    const says = { 'aria-label': label, 'aria-description': note, 'aria-disabled': state & 2 ? 'true' : '', ...{
      checkbox: { 'aria-checked': is(1) }, switch: { 'aria-checked': is(1) }, radio: { 'aria-checked': is(1) },
      tab: { 'aria-selected': is(8) }, option: { 'aria-selected': is(8) },
      dialog: { 'aria-modal': 'true' },
      textbox: { 'aria-multiline': is(16), 'aria-readonly': is(32) },
      progressbar: { 'aria-valuenow': a, 'aria-valuemin': b, 'aria-valuemax': c },
      listitem: { 'aria-posinset': a, 'aria-setsize': b },
      combobox: {
        'aria-haspopup': 'listbox', 'aria-expanded': is(4), 'aria-controls': state & 4 ? list + 1 : '',
        'aria-activedescendant': a > 0 ? list + a : '',
      },
    }[role] };
    for (const name in says) {
      if (!says[name]) el.removeAttribute(name);
      else if (el.getAttribute(name) !== says[name]) el.setAttribute(name, says[name]);
    }
  };
  /// Brings the mirror up to date: changes only what differs.
  const reflect = () => {
    const [focus, ...lines] = news.split('\x1e'), now = new Map(), last = new Map();
    const had = mirror.contains(document.activeElement);
    news = null;
    for (const line of lines) now.set(line.slice(0, line.indexOf('\x1f')), line);
    for (const [id, { el }] of shown) if (!now.has(id)) { el.remove(); shown.delete(id); }
    for (const [id, line] of now) {
      let m = shown.get(id);
      if (m?.line !== line) {
        const parts = line.split('\x1f'), role = parts[2];
        if (!m) {
          const el = document.createElement(role === 'slider' ? 'input' : 'div');
          if (role === 'slider') { el.type = 'range'; el.step = 'any'; } else if (role) el.setAttribute('role', role);
          el.id = 'w' + id;
          shown.set(id, m = { el, parts: [] });
        }
        fill(m.el, parts, m.parts);
        Object.assign(m, { line, parts });
      }
      const around = shown.get(m.parts[1])?.el ?? mirror, before = last.get(around);
      const next = before ? before.nextSibling : around.firstChild;
      if (next !== m.el) around.insertBefore(m.el, next);
      last.set(around, m.el);
    }
    if (focus !== focused || had && !mirror.contains(document.activeElement)) left = true;
    focused = focus;
  };
  /// Passes on what a screen reader does with an element: 0 pressed, 1 focused, 2 moved.
  const act = (e, what) => {
    const el = e.target.closest('[role], input');
    if (moving || !el || el === mirror) return;
    call('weft_act', ...el.id.slice(1).split('.').map(Number), what, Number(el.value) || 0);
    if (el.type === 'range') return;
    // The program may have had its focus there already, and then does not tell.
    if (!typing) left = true;
    else if (document.activeElement !== typed) typed.focus({ preventScroll: true });
  };
  mirror.addEventListener('click', e => act(e, 0));
  mirror.addEventListener('focusin', e => act(e, 1));
  mirror.addEventListener('input', e => act(e, 2));

  const copyOut = text => {
    const old = () => {
      // Without https the clipboard is reached only through a selected element.
      const t = document.createElement('textarea'), was = document.activeElement;
      t.value = text;
      document.body.append(t);
      t.select();
      document.execCommand('copy');
      t.remove();
      was?.focus({ preventScroll: true });
    };
    if (navigator.clipboard) navigator.clipboard.writeText(text).catch(old); else old();
  };

  // ---- Letters that the program has no font for: the browser's own fonts, emoji in color.
  const paper = document.createElement('canvas').getContext('2d', { willReadFrequently: true });
  const setFont = (size, bold) => { paper.font = `${bold ? 'bold ' : ''}${size}px system-ui, sans-serif`; };
  /// Signs such as ▶ stay letters where a browser would rather show an emoji.
  const plain = s => /^\p{Emoji}$/u.test(s) && !/\p{Emoji_Presentation}/u.test(s) ? s + '\uFE0E' : s;
  const drawText = (text, size, bold) => {
    setFont(size, bold);
    const m = paper.measureText(text);
    const left = Math.floor(-m.actualBoundingBoxLeft) - 1, top = Math.ceil(m.actualBoundingBoxAscent) + 1;
    const w = Math.ceil(m.actualBoundingBoxRight) + 1 - left, h = Math.ceil(m.actualBoundingBoxDescent) + 1 + top;
    if (!(w > 2 && h > 2)) return 0;
    const { canvas: sheet } = paper;
    // A new size also takes away the font.
    if (sheet.width < w || sheet.height < h) { sheet.width = Math.max(sheet.width, w); sheet.height = Math.max(sheet.height, h); setFont(size, bold); }
    paper.clearRect(0, 0, sheet.width, sheet.height);
    paper.fillStyle = '#0f0';
    paper.fillText(text, -left, top);
    const { data } = paper.getImageData(0, 0, w, h);
    // What has another color than it was given is a picture.
    let color = false;
    for (let i = 0; i < data.length && !color; i += 4) color = data[i + 3] > 200 && (data[i] > 9 || data[i + 1] < 246 || data[i + 2] > 9);
    const head = new Uint8Array(new Int32Array([left, top, w, h, +color]).buffer);
    return give(head, color ? data : data.filter((_, i) => i % 4 === 3));
  };

  // ---- What stays between visits, connections, files.
  const place = 'weft:' + location.pathname;
  const sockets = new Map();
  const openSocket = (id, url) => {
    const tell = (what, text = '') => { if (sockets.has(id)) call('weft_socket', id, what, pass(text)); };
    const s = { early: [] };
    sockets.set(id, s);
    // Later: the program is busy with the element that asks.
    const failed = e => setTimeout(() => tell(3, String(e.message || e)));
    try {
      const at = new URL(url, location.href);
      at.protocol = at.protocol.replace('http', 'ws');
      s.line = new WebSocket(at);
    } catch (e) { return failed(e); }
    s.line.binaryType = 'arraybuffer';
    let was = false;
    s.line.onopen = () => { was = true; s.early.forEach(t => s.line.send(t)); s.early = []; tell(0); };
    s.line.onmessage = e => tell(1, typeof e.data === 'string' ? e.data : text8.decode(e.data));
    // The browser does not say why a connection failed.
    s.line.onclose = e => was && e.code !== 1006 ? tell(2) : tell(3, 'connection failed: ' + url);
  };
  const choose = (id, several, kinds) => {
    const none = () => call('weft_chosen', id);
    if (navigator.userActivation && !navigator.userActivation.isActive) {
      console.warn('FileDialog: a browser opens it only after a click or a key');
      return void setTimeout(none);
    }
    const field = document.createElement('input');
    field.type = 'file';
    field.multiple = several;
    field.accept = kinds;
    field.hidden = true;
    field.oncancel = () => { field.remove(); none(); };
    field.onchange = async () => {
      field.remove();
      for (const f of field.files) {
        const name = utf8.encode(f.name);
        try {
          const data = new Uint8Array(await f.arrayBuffer());
          call('weft_file', id, name.length, give(name, data));
        } catch (e) { console.error(f.name, e); }
      }
      none();
    };
    // Some browsers forget a field that is not on the page.
    document.body.append(field);
    field.click();
  };
  const saveFile = (name, data) => {
    const a = document.createElement('a');
    a.href = URL.createObjectURL(new Blob([data]));
    a.download = name;
    a.click();
    setTimeout(() => URL.revokeObjectURL(a.href), 60000);
  };

  const weft = {
    now: () => performance.now(),
    zone: at => -new Date(at).getTimezoneOffset(),
    wake_up: wake,
    show: (at, w, h, x, y, dw, dh) =>
      screen.putImageData(new ImageData(new Uint8ClampedArray(app.memory.buffer, at, w * h * 4), w, h), 0, 0, x, y, dw, dh),
    title: (at, len) => { document.title = read(at, len); canvas.setAttribute('aria-label', document.title); },
    copy: (at, len) => copyOut(read(at, len)),
    failed: (at, len) => fail(read(at, len)),
    caret: (on, x, y, w, h) => {
      const at = canvas.getBoundingClientRect();
      Object.assign(typed.style, { left: at.x + scrollX + x + 'px', top: at.y + scrollY + y + 'px', width: Math.max(w, 1) + 'px', height: h + 'px' });
      typing = !!on;
      left = !on;
      if (!on) return;
      typed.ariaHidden = null;
      if (document.activeElement !== typed) typed.focus({ preventScroll: true });
    },
    field: (at, len, from, size, multiline) => {
      typed.ariaLabel = read(at, len);
      typed.ariaMultiLine = String(!!multiline);
      // The field itself holds only what is being typed.
      typed.ariaDescription = read(from, size).slice(0, 200);
      // From one field to another the focus stays here, but the new name has to be heard.
      if (document.activeElement === typed && !composing) typed.blur();
    },
    reflect: (at, len) => { news = read(at, len); },
    width_of: (at, len, bold) => { setFont(100, bold); return paper.measureText(plain(read(at, len))).width / 100; },
    draw_text: (at, len, size, bold) => drawText(plain(read(at, len)), size, bold),
    // A browser may be told to keep nothing.
    recall: () => { try { const t = localStorage.getItem(place); return t === null ? -1 : pass(t); } catch { return -1; } },
    store: (at, len) => { try { localStorage.setItem(place, read(at, len)); } catch (e) { console.warn(e); } },
    socket_open: (id, at, len) => openSocket(id, read(at, len)),
    socket_send: (id, at, len) => {
      const s = sockets.get(id), text = read(at, len);
      if (s?.line?.readyState === 1) s.line.send(text); else s?.early.push(text);
    },
    socket_close: id => { const s = sockets.get(id); sockets.delete(id); s?.line?.close(); },
    choose: (id, several, at, len) => choose(id, !!several, read(at, len)),
    save_file: (at, len, from, size) => saveFile(read(at, len), new Uint8Array(app.memory.buffer, from, size).slice()),
    send: (id, at, hasBody) => {
      const p = new Uint32Array(app.memory.buffer, at, 8);
      const [method, url, lines, body] = [0, 2, 4, 6].map(i => read(p[i], p[i + 1]));
      const headers = lines.split('\n').filter(Boolean).map(l => [l.slice(0, l.indexOf(':')), l.slice(l.indexOf(':') + 1).trim()]);
      fetch(url, { method, headers, body: hasBody ? body : undefined })
        .then(async r => [r.status, await r.text()], e => [0, String(e.message || e)])
        .catch(e => [0, String(e)])
        .then(([status, text]) => call('weft_answer', id, status, pass(text)));
    },
  };

  try {
    const from = fetch('app.wasm').then(r => { if (!r.ok) throw new Error('app.wasm: HTTP ' + r.status); return r; });
    // A server that does not know the type of .wasm: compile it whole.
    const built = await WebAssembly.instantiateStreaming(from, { weft })
      .catch(async () => WebAssembly.instantiate(await (await fetch('app.wasm')).arrayBuffer(), { weft }));
    app = built.instance.exports;
  } catch (e) { return fail(String(e)); }
  document.body.append(mirror, typed);
  call('weft_start', pass(location.href));
  call('main', 0, 0);

  const fit = () => {
    const w = Math.max(innerWidth, call('weft_least', 0)), h = Math.max(innerHeight, call('weft_least', 1));
    const scale = devicePixelRatio, pw = Math.round(w * scale), ph = Math.round(h * scale);
    for (const el of [canvas, mirror]) Object.assign(el.style, { width: w + 'px', height: h + 'px' });
    if (canvas.width !== pw || canvas.height !== ph) { canvas.width = pw; canvas.height = ph; }
    call('weft_resize', pw, ph, scale);
  };
  addEventListener('resize', fit);
  fit();
  canvas.focus({ preventScroll: true });

  // ---- The mouse, and a finger: a still one presses, a moving one scrolls.
  let finger = null;
  const point = (what, x, y) => { canvas.style.cursor = call('weft_pointer', what, x, y) ? 'text' : ''; };
  const at = e => { const r = canvas.getBoundingClientRect(); return [e.clientX - r.x, e.clientY - r.y]; };
  canvas.addEventListener('pointerdown', e => {
    if (e.button) return;
    e.preventDefault();
    canvas.setPointerCapture(e.pointerId);
    const [x, y] = at(e);
    point(0, x, y);
    if (e.pointerType === 'touch') finger = { x, y, from: y, moved: false };
    else point(e.shiftKey ? 4 : 1, x, y);
  });
  canvas.addEventListener('pointermove', e => {
    const [x, y] = at(e);
    if (!finger) return point(0, x, y);
    finger.moved ||= Math.abs(y - finger.from) > 8;
    if (finger.moved) { call('weft_wheel', finger.x, finger.from, finger.y - y); finger.y = y; }
  });
  canvas.addEventListener('pointerup', e => {
    if (e.button) return;
    const [x, y] = at(e);
    if (finger && !finger.moved) point(1, x, y);
    if (!finger?.moved) point(2, x, y);
    if (finger) point(3, 0, 0);
    finger = null;
  });
  canvas.addEventListener('pointercancel', () => { finger = null; point(2, -1, -1); point(3, 0, 0); });
  canvas.addEventListener('pointerleave', () => point(3, 0, 0));
  canvas.addEventListener('wheel', e => {
    const [x, y] = at(e), step = [1, 16, innerHeight][e.deltaMode];
    if (!e.ctrlKey && call('weft_wheel', x, y, e.deltaY * step)) e.preventDefault();
  }, { passive: false });

  // ---- The keyboard.
  addEventListener('keydown', e => {
    if (e.isComposing) return;
    const cmd = e.ctrlKey || e.metaKey;
    // Pasted text comes with the `paste` event.
    if (cmd && e.code === 'KeyV') return;
    if (!cmd && e.key.length === 1 && e.key !== ' ') return;
    // A slider of the mirror moves by itself.
    if (e.target.type === 'range' && /^(Arrow|Home|End|Page)/.test(e.key)) return;
    const mods = (e.shiftKey ? 1 : 0) | (cmd ? 2 : 0) | (e.altKey ? 4 : 0);
    if (call('weft_key', pass(e.key + '\n' + e.code), mods)) e.preventDefault();
  });
  typed.addEventListener('compositionstart', () => { composing = true; });
  typed.addEventListener('compositionupdate', e => {
    const len = pass(e.data);
    call('weft_compose', len, len);
  });
  typed.addEventListener('compositionend', e => {
    composing = false;
    typed.value = '';
    call('weft_compose', 0, 0);
    call('weft_text', pass(e.data));
  });
  typed.addEventListener('input', () => {
    if (composing) return;
    const text = typed.value;
    typed.value = '';
    if (text) call('weft_text', pass(text));
  });
  addEventListener('paste', e => {
    const text = e.clipboardData?.getData('text/plain');
    e.preventDefault();
    if (text) call('weft_paste', pass(text));
  });
})();

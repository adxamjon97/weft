// The part of a live page that is the same for every program. The page gives V() (the whole
// picture as HTML), the state S, the handlers h0, h1... and SHORTCUT (the handler of the window).

// ---- Drawing: only what differs is changed, so the focus, the caret, the scroll and running
// transitions stay, and an element that goes away can finish its `exit`.

const _calm = matchMedia('(prefers-reduced-motion: reduce)').matches;
// Also when the program says `animations: false`.
const _still = () => _calm || !!document.querySelector('.w-win[data-calm]');
const _key = n => n.nodeType === 1 ? n.getAttribute('data-n') || n.nodeName : '#' + n.nodeType;
const _place = n => n.nodeType === 1 ? n.getAttribute('data-w') : null;
const _base = n => _key(n).split(':')[0];

/// spec: "kind ms easing"
function _move(el, spec, out) {
  const [kind, ms, easing] = spec.split(' ');
  const off = { opacity: 0, offset: out ? 1 : 0 };
  if (kind === 'slide') off.transform = 'translateY(16px)';
  if (kind === 'scale') off.transform = 'scale(0.85)';
  return el.animate([off], { duration: +ms, easing, fill: out ? 'forwards' : 'none' });
}

function _enter(el) {
  if (_still() || el.nodeType !== 1) return;
  if (el.dataset.in) _move(el, el.dataset.in);
  el.querySelectorAll('[data-in]').forEach(x => _move(x, x.dataset.in));
}

function _leave(el) {
  if (el._out) return;
  if (_still() || el.nodeType !== 1 || !el.dataset.out) return el.remove();
  // Its row may come anew: nothing more is read from this one.
  [el, ...el.querySelectorAll('[data-o],[data-h]')].forEach(x => {
    x.removeAttribute('data-o');
    x.removeAttribute('data-h');
  });
  el.inert = true;
  el._out = _move(el, el.dataset.out, true);
  el._out.onfinish = () => el.remove();
}

// Set by web_rows.js: a page with `for` compares only the rows whose HTML has changed.
let _page = () => V(), _new = n => document.importNode(n, true), _touched = () => {};
// Another picture is needed: something has changed while this one was made.
let _more = false;

/// Makes the children of `from` the same as those of `to`.
function _children(from, to) {
  const old = [...from.childNodes], now = [...to.childNodes], same = new Map(), pool = new Map();
  const put = (m, k, n) => m.has(k) ? m.get(k).push(n) : m.set(k, [n]);
  old.forEach(o => put(pool, _key(o), o));
  now.forEach(n => {
    const o = (pool.get(_key(n)) || []).shift();
    if (o) same.set(n, o);
  });
  // Rows whose value changed, not rows that came or went: as many gone as new.
  const gone = new Map(), come = new Map(), taken = new Set(same.values());
  old.forEach(o => { if (!taken.has(o) && !o._out) put(gone, _base(o), o); });
  now.forEach(n => { if (!same.has(n)) put(come, _base(n), n); });
  come.forEach((list, k) => {
    const were = gone.get(k) || [];
    // In a list that writes the rows in view they also have to stand in the same places.
    if (were.length === list.length && list.every((n, i) => _place(n) === _place(were[i]))) {
      list.forEach((n, i) => same.set(n, were[i]));
      gone.delete(k);
    }
  });
  gone.forEach(list => list.forEach(_leave));
  let at = from.firstChild;
  for (const n of now) {
    const o = same.get(n);
    if (o && o._out) { o._out.cancel(); o._out = null; }
    while (at && at._out) at = at.nextSibling;
    if (!o) {
      const el = _new(n);
      from.insertBefore(el, at);
      _enter(el);
    } else {
      if (o === at) at = at.nextSibling; else from.insertBefore(o, at);
      const next = _patch(o, n);
      if (next !== o) o.replaceWith(next);
    }
  }
}

function _patch(el, n) {
  if (n.nodeName === 'W-R') {
    if (el.nodeType === 1 && el.getAttribute('data-h') === n.getAttribute('data-h')) return el;
    n = _full(n);
  }
  if (el.nodeName !== n.nodeName) return _new(n);
  if (el.nodeType !== 1) {
    if (el.data !== n.data) el.data = n.data;
    return el;
  }
  const tag = el.nodeName, bound = el.hasAttribute('data-i');
  // What the user typed stays, unless the program says otherwise.
  const text = tag === 'TEXTAREA' || tag === 'INPUT' && n.type !== 'checkbox' && n.type !== 'radio';
  const set = text && (bound ? el.value !== n.value : el.defaultValue !== n.defaultValue);
  const check = tag === 'INPUT' && !text && (bound || el.defaultChecked !== n.defaultChecked);
  const chosen = s => [...s.options].findIndex(o => o.defaultSelected);
  const pick = tag === 'SELECT' && (bound || chosen(el) !== chosen(n));
  for (const a of [...el.attributes]) if (!n.hasAttribute(a.name)) el.removeAttribute(a.name);
  for (const a of n.attributes) if (el.getAttribute(a.name) !== a.value) el.setAttribute(a.name, a.value);
  if (tag === 'TEXTAREA') {
    if (el.defaultValue !== n.defaultValue) {
      const typed = el.value;
      el.defaultValue = n.defaultValue;
      if (!set) el.value = typed;
    }
  } else {
    _children(el, n);
  }
  if (set) {
    const caret = tag === 'TEXTAREA' || el.type === 'text' ? el.selectionStart : null;
    el.value = n.value;
    if (caret != null) el.setSelectionRange(caret, caret);
  }
  if (check) {
    el._on = n.defaultChecked;
    if (el.checked !== el._on) el.checked = el._on;
  }
  if (pick) el.selectedIndex = chosen(n);
  return el;
}

let _dialog = null, _before = null;
const _live = el => !el.closest('[inert]');

// Set by web_outs.js: brings S up to date with what elements say of themselves.
let _sync = () => false, _after = () => {}, _busy = false;
// Set by web_lists.js: true when a list needs rows that are not written.
let _look = () => false;
// Set by web_watch.js: true when a handler of a changed property has run.
let _watch = () => false;

function R() {
  _busy = true;
  try { _draw(); _after(); } finally { _busy = false; }
}

function _draw() {
  for (let i = 0, runs = 0; i < 5; i++) {
    while (_watch()) if (++runs > 1000) throw new Error('weft: a property changes itself without end');
    _more = false;
    _paint();
    if (!_look() && !_more) return;
  }
}

function _paint() {
  const app = document.getElementById('app'), page = document.createElement('template');
  const active = document.activeElement;
  page.innerHTML = _page();
  _children(app, page.content);
  if (active !== document.activeElement && active && active.isConnected && _live(active)) active.focus({ preventScroll: true });
  // A dialog takes the focus and gives it back.
  const open = [...app.querySelectorAll('.w-dlg')].filter(_live).pop() || null;
  if (open !== _dialog) {
    if (!_dialog) _before = document.activeElement;
    _dialog = open;
    if (open) {
      if (!open.contains(document.activeElement)) open.focus();
    } else if (_before && _before.isConnected) _before.focus();
  }
}

// ---- What the user does.

function _run(el, k, e, a, b) {
  const row = el.getAttribute('data-le');
  window._L = row ? JSON.parse(row) : {};
  window['h' + k](e, a, b);
}

/// The mouse has selected a `selectable` text inside `t`: not a click on the card around it.
let _selected = () => false;
document.addEventListener('mousedown', d => {
  _selected = (e, t) => {
    const sel = getSelection(), from = sel.anchorNode && sel.anchorNode.parentElement;
    // A key clicks too, with detail 0. A press inside an old selection ends it only after the click.
    return e.detail === 1 && !sel.isCollapsed && Math.hypot(e.clientX - d.clientX, e.clientY - d.clientY) > 3
      && from && t.contains(from) && from.closest('.w-sel');
  };
}, true);

document.addEventListener('click', e => {
  const t = e.target.closest('[data-c],label,input,select,textarea');
  if (!t || !t.hasAttribute('data-c') || _selected(e, t)) return;
  _run(t, t.getAttribute('data-c'), e);
  R();
});

document.addEventListener('input', e => {
  const t = e.target, k = t.getAttribute('data-i'), signal = t.getAttribute('data-s');
  const select = t.nodeName === 'SELECT';
  const v = t.type === 'checkbox' || t.type === 'radio' ? t.checked
    : t.type === 'range' ? parseFloat(t.value)
    : select ? +t.value : t.value;
  const name = select ? t.selectedOptions[0].text : null;
  if (k) S[k] = v;
  _touched(t);
  if (select && t.hasAttribute('data-t')) S[t.getAttribute('data-t')] = name;
  // The browser has turned off the others of the group without a word.
  const off = t.type !== 'radio' ? [] : [...document.querySelectorAll('input[type=radio]')]
    .filter(r => r !== t && r.name === t.name && (r._on ?? r.defaultChecked));
  off.forEach(r => {
    r._on = false;
    if (r.hasAttribute('data-i')) S[r.getAttribute('data-i')] = false;
    _touched(r);
  });
  t._on = v;
  const read = _sync('text checked value currentIndex currentText');
  off.forEach(r => { if (r.hasAttribute('data-s')) _run(r, r.getAttribute('data-s'), e, false); });
  if (signal) _run(t, signal, e, v, name);
  if (read || k || signal || off.length || t.hasAttribute('data-t')) R();
});

/// Tells the window about a key; false when it does not listen.
function _shortcut(name, e) {
  if (SHORTCUT === null) return;
  const h = window['h' + SHORTCUT];
  // The browser keeps its own keys (Ctrl+R) unless the program names them.
  if (h.toString().includes('"' + name + '"')) e.preventDefault();
  window._L = {};
  h(e, name);
  R();
}

document.addEventListener('keydown', e => {
  if (e.isComposing) return;
  const t = e.target, tag = t.nodeName, cmd = e.ctrlKey || e.metaKey;
  const line = tag === 'INPUT' && t.type === 'text', code = t.hasAttribute && t.hasAttribute('data-code');
  const chord = (cmd ? 'Ctrl+' : '') + (e.shiftKey ? 'Shift+' : '') + (e.altKey ? 'Alt+' : '');
  if (/^F([1-9]|1[0-2])$/.test(e.key)) return _shortcut(chord + e.key, e);
  if (cmd) {
    // By the place of the key: Ctrl+S works in the Russian layout too.
    const m = /^(?:Key([A-Z])|Digit([0-9])|(Enter|Space))$/.exec(e.code);
    const name = m && (m[1] || m[2] || m[3]);
    if (name && !'ACXVZY'.includes(name) && !e.getModifierState('AltGraph')) _shortcut(chord + name, e);
    return;
  }
  if (e.key === 'Enter' || e.key === ' ') {
    const act = tag !== 'BUTTON' && t.hasAttribute && t.hasAttribute('data-c');
    if (act || e.key === 'Enter' && (t.type === 'checkbox' || t.type === 'radio')) {
      e.preventDefault();
      if (!e.repeat) t.click();
    } else if (line && e.key === 'Enter' && t.hasAttribute('data-enter')) {
      _run(t, t.getAttribute('data-enter'), e, t.value);
      R();
    }
  } else if (e.key === 'Escape') {
    const own = tag === 'BODY' || line || code || t === _dialog;
    if (!own || line || code) t.blur();
    if (own) _shortcut('Escape', e);
  } else if (line && (e.key === 'ArrowUp' || e.key === 'ArrowDown')) {
    _shortcut(e.key.slice(5), e);
  } else if (e.code === 'Tab' && _dialog) {
    // Tab goes round inside an open dialog. (By the place: WebKit on Linux gives Shift+Tab no name.)
    const all = [..._dialog.querySelectorAll('button,input,select,textarea,[tabindex="0"]')].filter(_live);
    const i = all.indexOf(t), end = e.shiftKey ? 0 : all.length - 1;
    if (!all.length || i < 0 || i === end) {
      e.preventDefault();
      if (all.length) all[e.shiftKey ? all.length - 1 : 0].focus();
    }
  }
});

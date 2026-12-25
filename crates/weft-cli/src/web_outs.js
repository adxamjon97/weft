
// ---- What elements write themselves. One that is read carries data-o="hovered actualWidth", and
// in a row data-k=":2", which goes into the key: S["7.hovered:2"]. OUTS has all names that are read.

let _hover = null, _press = null, _stuck = false;
const _flags = 'hovered focused pressed', _on = new Set();

/// The element of the program that takes the clicks at `t`.
function _own(t) {
  const el = t && t.closest && t.closest('.w-tabs,.w-code,:is(button,label,input,select,textarea,[data-c])[data-n]');
  return el && el.className === 'w-tabs' ? el.parentNode : el;
}

/// The field of a CodeEditor is inside it.
const _field = el => el.querySelector('textarea') || el;
/// Line and column of the caret.
const _caret = el => (f => f.value.slice(0, f.selectionEnd).split('\n'))(_field(el));
/// Whether the list of a ComboBox is open; an old browser cannot tell.
const _opened = el => CSS.supports('selector(:open)') && el.matches(':open');
const _read = {
  hovered: el => el === _hover,
  focused: el => el === _own(document.activeElement),
  pressed: el => el === _press,
  actualWidth: el => el.offsetWidth,
  actualHeight: el => el.offsetHeight,
  scrollY: el => el.scrollTop,
  text: el => _field(el).value,
  checked: el => el.querySelector('input').checked,
  value: el => +el.value,
  currentIndex: el => el.value === '' ? -1 : +el.value,
  currentText: el => +el.value >= 0 && el.selectedOptions[0] ? el.selectedOptions[0].text : '',
  open: el => _opened(el),
  line: el => _caret(el).length,
  column: el => [..._caret(el).pop()].length + 1,
};

/// Elements for which some of the flags may be set.
const _flagged = () => [_hover, _press, _own(document.activeElement)].filter(el => el && el.isConnected && el.dataset.o);

/// Reads `names` of all elements, or of `only`; true when something is not what it was.
_sync = (names, only) => {
  const list = names.split(' ').filter(p => OUTS.split(' ').includes(p)), seen = new Set();
  let changed = false;
  const put = (k, v) => { if (S[k] !== v) { S[k] = v; changed = true; } };
  const find = list.filter(p => !_flags.includes(p)).map(p => `[data-o~=${p}]`).join();
  const all = only || [...find ? document.querySelectorAll(find) : [], ...names.includes(_flags) ? _flagged() : []];
  for (const el of all) for (const p of el.dataset.o.split(' ')) {
    if (!list.includes(p)) continue;
    const state = p === 'scrollY' && el.dataset.i, v = _read[p](el);
    const k = state || _key(el).split(':')[0] + '.' + p + (el.dataset.k || '');
    put(k, v);
    if (state) el._y = String(v);
    if (v === true && _flags.includes(p)) { seen.add(k); _on.add(k); }
  }
  // The pointer or the focus was on an element that is gone.
  if (names.includes(_flags)) _on.forEach(k => { if (!seen.has(k)) { _on.delete(k); if (k in S) put(k, false); } });
  return changed;
};

const _check = (names, only) => { if (!_busy && _sync(names, only)) R(); };

// After a transition, a picture that has come, a new size of the page. In the next frame, because
// a change made right here would make the observer complain.
const _sizes = new ResizeObserver(() => requestAnimationFrame(() => {
  if (!_stuck) _check('actualWidth actualHeight');
}));

_after = () => {
  for (let i = 0; i < 5; i++) {
    document.querySelectorAll('[data-y]').forEach(el => {
      if (el._y === el.dataset.y) return;
      el._y = el.dataset.y;
      el.scrollTop = +el._y;
    });
    if (OUTS.includes('actual')) document.querySelectorAll('[data-o*=actual]').forEach(el => {
      if (!el._seen) { el._seen = true; _sizes.observe(el); }
    });
    _stuck = false;
    if (!_sync(Object.keys(_read).join(' '))) return;
    _draw();
  }
  // As `width: width + 1` in a parent that fits its content: wait for the user.
  _stuck = true;
  console.warn('weft: a size depends on itself');
};

const _over = el => { if (el !== _hover) { _hover = el; _check(_flags); } };
const _down = el => { if (el !== _press) { _press = el; _check(_flags); } };
document.addEventListener('pointerover', e => _over(_own(e.target)));
document.addEventListener('pointerout', e => { if (!e.relatedTarget) _over(null); });
document.addEventListener('pointerdown', e => {
  const el = _own(e.target);
  if (!e.button) _down(el && el.nodeName === 'BUTTON' ? el : null);
});
document.addEventListener('pointerup', () => _down(null));
document.addEventListener('pointercancel', () => _down(null));
document.addEventListener('focusin', () => _check(_flags));
document.addEventListener('focusout', e => { if (!e.relatedTarget) _check(_flags); });
document.addEventListener('selectionchange', () => _check('line column'));
// The browser does not say when a list opens or closes: it is looked at while one may be open.
if (OUTS.split(' ').includes('open')) {
  let left = 0;
  const look = () => {
    _check('open');
    if (document.querySelector('select:open')) left = 10;
    if (left-- > 0) requestAnimationFrame(look);
  };
  if (CSS.supports('selector(:open)')) for (const kind of ['pointerdown', 'keydown', 'click'])
    document.addEventListener(kind, e => {
      if (e.target.nodeName !== 'SELECT') return;
      if (left <= 0) requestAnimationFrame(look);
      left = 10;
    });
}
document.addEventListener('scroll', e => {
  if (e.target.dataset && e.target.dataset.o) _check('scrollY', [e.target]);
}, true);

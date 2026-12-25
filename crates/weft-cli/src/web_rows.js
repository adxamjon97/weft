
// ---- Rows of `for`. V() writes each as <w-r data-h="its number">, and its element carries the
// same number: only a row whose HTML is another than before is read and compared.

let _rows = new Map(), _was = _rows, _html = new Map(), _last = 0;

function _row(h) {
  if (!h) return h;
  let k = _rows.get(h);
  if (!k) {
    _rows.set(h, k = _was.get(h) || ++_last);
    _html.set(k, h);
  }
  return `<w-r data-h="${k}" ${/data-n="[^"]*"( data-w="\d+")?/.exec(h)[0]}></w-r>`;
}

const _whole = k => _open(_a(_html.get(k), ` data-h="${k}"`));
/// Puts new rows in place of their marks; the others are in the page already.
const _open = s => s.replace(/<w-r data-h="(\d+)"[^]*?><\/w-r>/g, (m, k) => _was.has(_html.get(+k)) ? m : _whole(+k));

/// What a mark stands for.
function _full(n) {
  if (n.nodeName !== 'W-R') return n;
  const t = document.createElement('template');
  t.innerHTML = _whole(+n.dataset.h);
  return t.content.firstChild;
}

_page = () => {
  _was = _rows;
  _rows = new Map();
  _html = new Map();
  return _open(V());
};

_new = n => {
  const el = document.importNode(_full(n), true);
  if (el.nodeType === 1) el.querySelectorAll('w-r').forEach(m => m.replaceWith(_new(m)));
  return el;
};

/// The user has changed something in `el`: its rows are not what was written.
_touched = el => {
  while (el = el && el.closest('[data-h]')) {
    el.removeAttribute('data-h');
    el = el.parentNode;
  }
};

const _counts = new Map();
/// The items `m` of a loop; the state of rows that are no more is dropped. `at` is the row the
/// loop is in, `ids` are the elements in it that have state: S["7.open:2:0"].
function _trim(m, loop, at, ids) {
  const n = m.length, was = _counts.get(loop + at);
  _counts.set(loop + at, n);
  if (n < was) for (const k of Object.keys(S)) {
    const row = k.slice(k.indexOf(':'));
    if (row.startsWith(at + ':') && parseInt(row.slice(at.length + 1)) >= n && ids.includes(parseInt(k))) delete S[k];
  }
  return m;
}

/// Calls `f` when a row is there for the first time.
function _once(k, f) {
  if (!S[k]) {
    const me = S[k] = {};
    f(() => S[k] === me);
    _more = true;
  }
  return '';
}

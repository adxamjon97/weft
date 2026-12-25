
// ---- Lists with `rowHeight` write only the rows in view and some around them, as the native
// build does; empty boxes stand for the others. S["7.win"] is what the list shows.

function _win(k, size, gap, m, f) {
  if (!(size > 0)) {
    S[k] = null;
    return m.map(f).join('');
  }
  const pitch = size + gap, n = m.length, w = S[k] || (S[k] = { y: 0, h: innerHeight, keep: [] });
  const top = Math.max(0, Math.min(w.y, n * pitch - w.h));
  const from = Math.max(0, Math.floor(top / pitch) - 12), to = Math.min(n, Math.ceil((top + w.h) / pitch) + 12);
  Object.assign(w, { pitch, n, from, to });
  const shown = w.keep.filter(i => i < n && (i < from || i >= to));
  for (let i = from; i < to; i++) shown.push(i);
  let out = '', at = 0;
  const skip = i => {
    if (i > at) out += `<div data-n="gap" style="flex:none;height:${(i - at) * pitch - gap}px!important"></div>`;
    at = i + 1;
  };
  shown.sort((a, b) => a - b).forEach(i => {
    skip(i);
    out += f(m[i], i);
  });
  skip(n);
  return out;
}

const _grown = new ResizeObserver(() => requestAnimationFrame(() => { if (_look()) R(); }));

_look = () => {
  let more = false;
  document.querySelectorAll('[data-win]').forEach(el => {
    const w = S[el.dataset.win];
    if (!w) return;
    if (!el._win) { el._win = true; _grown.observe(el); }
    w.y = el.scrollTop;
    w.h = el.clientHeight;
    // The row with the focus stays, and those where the browser alone knows what the user typed.
    w.keep = [...el.children].filter(r => r._typed || r.contains(document.activeElement)).map(r => +r.dataset.w);
    if (w.from > Math.max(0, w.y / w.pitch - 2) || w.to < Math.min(w.n, (w.y + w.h) / w.pitch + 2)) more = true;
  });
  return more;
};

document.addEventListener('scroll', e => {
  if (e.target.dataset && e.target.dataset.win && !_busy && _look()) R();
}, true);
document.addEventListener('input', e => {
  const row = !e.target.dataset.i && e.target.closest('[data-w]');
  if (row) row._typed = true;
}, true);

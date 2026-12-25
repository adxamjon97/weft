
// ---- CodeEditor: a textarea, and behind it a canvas with the line numbers, the breakpoints, the
// lines under the text and the wavy marks. They live in the shadow of the element, where R() does
// not look. What to draw is in data-code of the textarea, as JSON.

const _edits = () => document.querySelectorAll('.w-code');
const _area = box => box.querySelector('textarea');
const _conf = box => JSON.parse(_area(box).dataset.code);
const _spot = area => {
  const up = area.value.slice(0, area.selectionDirection === 'backward' ? area.selectionStart : area.selectionEnd).split('\n');
  return [up.length, [...up.pop()].length + 1];
};

function _code(box) {
  const area = _area(box), c = _conf(box);
  if (!box.shadowRoot) {
    box.attachShadow({ mode: 'open' }).innerHTML =
      '<style>canvas{position:absolute;inset:0;width:100%;height:100%;pointer-events:none}div{flex:none}'
      + '::slotted(textarea){position:relative;flex:1;min-width:0}</style><canvas></canvas><div></div><slot></slot>';
    box._at = [1, 1];
    new ResizeObserver(() => _code(box)).observe(box);
  }
  const [, canvas, gutter] = box.shadowRoot.children, look = getComputedStyle(area);
  const lines = area.value.split('\n'), g = canvas.getContext('2d'), dpr = devicePixelRatio || 1;
  const size = parseFloat(look.fontSize), high = parseFloat(look.lineHeight), font = `${size}px ${look.fontFamily}`;
  g.font = font;
  const cell = g.measureText('0').width, wide = 24 + (Math.max(3, String(lines.length).length) + 2) * cell;
  gutter.style.width = wide + 'px';

  // The program has moved the caret, or its debugger has stopped at a line.
  for (const [was, line] of [['_line', c.line], ['_stop', c.stop]]) {
    if (line === box[was]) continue;
    box[was] = line;
    if (!(line > 0) || line === _spot(area)[0]) continue;
    const l = Math.min(line, lines.length) - 1, at = lines.slice(0, l).join('\n').length + (l ? 1 : 0);
    area.setSelectionRange(at, at);
    const y = l * high, h = area.clientHeight;
    if (y < area.scrollTop || y + high > area.scrollTop + h) area.scrollTop = y - h / 2;
  }

  const w = box.clientWidth, h = box.clientHeight;
  canvas.width = Math.round(w * dpr);
  canvas.height = Math.round(h * dpr);
  g.scale(dpr, dpr);
  g.font = font;
  g.textBaseline = 'middle';
  g.textAlign = 'right';
  const caret = _spot(area)[0], first = Math.floor(area.scrollTop / high);
  const here = document.activeElement === area && area.selectionStart === area.selectionEnd;
  const top = l => l * high - area.scrollTop;
  const last = Math.min(lines.length, first + Math.ceil(h / high) + 1);
  for (let l = first; l < last; l++) {
    const n = l + 1, back = n === c.stop ? c.stopColor : here && n === caret ? c.active : null;
    if (back) { g.fillStyle = back; g.fillRect(0, top(l), w, high); }
    if (c.points.some(p => +p === n)) {
      g.fillStyle = '#e51400';
      g.beginPath();
      g.arc(13, top(l) + high / 2, 5, 0, 7);
      g.fill();
    }
    g.fillStyle = n === caret ? look.color : c.gutter;
    g.fillText(n, wide - 1.5 * cell, top(l) + high / 2 + 1);
  }
  g.beginPath();
  g.rect(wide, 0, w, h);
  g.clip();
  // Where the letter number `i` of a line is; a tab goes to the next stop.
  const x = (line, i) => [...line].slice(0, i).join('').split('\t').reduce((x, part, k) =>
    (k ? (Math.floor(x / cell / 4 + 1e-3) + 1) * 4 * cell : 0) + g.measureText(part).width, 0);
  for (const mark of c.marks) {
    const [l, a, b, kind] = mark.split(':'), line = lines[l - 1];
    if (line === undefined || l <= first || l > last) continue;
    const from = x(line, +a > 1 ? a - 1 : line.length - line.trimStart().length);
    const to = Math.max(+b ? x(line, +b) : x(line, Infinity), from + cell), y = top(l - 1) + high - 2;
    g.strokeStyle = kind === 'warning' ? c.warning : c.error;
    g.beginPath();
    for (let i = 0; from + 2 * i <= to; i++) g.lineTo(wide + from + 2 * i - area.scrollLeft, y - i % 2 * 2);
    g.stroke();
  }
}

/// Tells the program where the caret is now.
function _moved(box) {
  const area = _area(box), c = _conf(box), at = _spot(area), was = box._at;
  if (!was || at.join() === was.join()) return;
  box._at = at;
  if (c.lineKey) S[c.lineKey] = box._line = at[0];
  if (c.columnKey) S[c.columnKey] = at[1];
  if (c.moved !== undefined) _run(area, c.moved, null, ...at);
  if (c.lineKey || c.columnKey || c.moved !== undefined) R(); else _code(box);
}

const _paintAll = _paint;
_paint = () => { _paintAll(); _edits().forEach(_code); };

const _in = e => e.target.closest && e.target.closest('.w-code');
document.addEventListener('selectionchange', () => _edits().forEach(_moved));
for (const on of ['input', 'focusin', 'focusout'])
  document.addEventListener(on, e => { const box = _in(e); if (box) { _moved(box); _code(box); } });
document.addEventListener('scroll', e => { const box = e.target.closest && _in(e); if (box) _code(box); }, true);
document.addEventListener('mousedown', e => {
  const box = _in(e);
  if (!box || e.target !== box) return;
  e.preventDefault();
  const area = _area(box), c = _conf(box), high = parseFloat(getComputedStyle(area).lineHeight);
  area.focus({ preventScroll: true });
  const line = Math.floor((e.clientY - box.getBoundingClientRect().top + area.scrollTop) / high) + 1;
  if (c.clicked !== undefined) { _run(area, c.clicked, e, Math.min(line, area.value.split('\n').length)); R(); }
});

/// Replaces a part of the text as the user would, so that Ctrl+Z knows of it.
function _put(area, from, to, text) {
  area.setSelectionRange(from, to);
  if (!document.execCommand(text ? 'insertText' : 'delete', false, text)) {
    area.setRangeText(text, from, to, 'end');
    area.dispatchEvent(new InputEvent('input', { bubbles: true }));
  }
}

/// Changes whole lines of the selection and keeps them selected.
function _lines(area, change) {
  const v = area.value, a = area.selectionStart, b = area.selectionEnd, some = a !== b;
  const from = v.lastIndexOf('\n', a - 1) + 1, end = v.indexOf('\n', some && v[b - 1] === '\n' ? b - 1 : b);
  const to = end < 0 ? v.length : end, old = v.slice(from, to), now = change(old.split('\n')).join('\n');
  if (now === old) return;
  _put(area, from, to, now);
  const at = Math.max(from, a + now.length - old.length);
  if (some) area.setSelectionRange(from, from + now.length); else area.setSelectionRange(at, at);
  _moved(area.closest('.w-code'));
}

document.addEventListener('keydown', e => {
  const box = !e.isComposing && _in(e);
  if (!box) return;
  const area = _area(box), c = _conf(box), cmd = e.ctrlKey || e.metaKey;
  const done = () => { e.preventDefault(); e.stopPropagation(); };
  const name = e.code === 'Tab' ? 'Tab' : e.key.replace('Arrow', '');
  if (c.popup && !cmd && ['Up', 'Down', 'Enter', 'Tab', 'Escape'].includes(name)) {
    done();
    if (c.asked !== undefined) { _run(area, c.asked, e, name); R(); }
  } else if (area.readOnly) {
    // Nothing to change.
  } else if (name === 'Tab' && !cmd) {
    done();
    const a = area.selectionStart, b = area.selectionEnd;
    if (e.shiftKey) _lines(area, l => l.map(s => s.replace(/^(\t| {1,4})/, '')));
    else if (area.value.slice(a, b).includes('\n')) _lines(area, l => l.map(s => s && '\t' + s));
    else _put(area, a, b, '\t');
  } else if (name === 'Enter' && !cmd) {
    done();
    const a = area.selectionStart, v = area.value, line = v.slice(v.lastIndexOf('\n', a - 1) + 1, a);
    _put(area, a, area.selectionEnd, '\n' + /^[ \t]*/.exec(line)[0]);
  } else if (cmd && e.code === 'Slash' && c.comment) {
    done();
    _lines(area, l => {
      const all = l.every(s => !s.trim() || s.trimStart().startsWith(c.comment));
      return l.map(s => {
        const text = s.trimStart(), gap = s.slice(0, s.length - text.length);
        return !text ? s : gap + (all ? text.slice(c.comment.length).replace(/^ /, '') : c.comment + ' ' + text);
      });
    });
  }
}, true);

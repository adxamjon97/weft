
// ---- `onCountChanged`. W(see, shown) goes over the elements that have such handlers: see(place,
// value, handler) for each. As in the native build a branch of `if` listens on once it was shown.

let _seen = new Map();

_watch = () => {
  const was = _seen, run = [];
  _seen = new Map();
  W((k, v, f) => {
    if (typeof v === 'object') v = JSON.stringify(v);
    _seen.set(k, v);
    if (was.has(k) && !Object.is(was.get(k), v)) run.push(f);
  }, (k, now) => {
    if (now || was.has(k)) _seen.set(k, true);
    return _seen.has(k);
  });
  run.forEach(f => f());
  return run.length > 0;
};

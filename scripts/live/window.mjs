// Drives a program built with `weft build --browser` from the project `window` in a real browser:
//   node scripts/live/window.mjs folder [chrome | geckodriver | WebKitWebDriver]
import { createServer } from 'node:http';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import assert from 'node:assert/strict';
import { launch } from './browser.mjs';

const [folder, program = 'google-chrome'] = process.argv.slice(2);
const pause = ms => new Promise(r => setTimeout(r, ms));
let asked = '';
const server = createServer(async (q, a) => {
  if (q.url === '/answer') {
    let body = '';
    for await (const part of q) body += part;
    asked = `${q.method} ${q.headers['x-asked']} ${body}`;
    a.writeHead(201).end('salom');
  } else if (q.url === '/' || q.url === '/app.wasm') {
    // Without the type of the program: some servers do not know it.
    a.writeHead(200, q.url === '/' ? { 'content-type': 'text/html' } : {});
    a.end(readFileSync(join(folder, q.url === '/' ? 'index.html' : 'app.wasm')));
  } else a.writeHead(404).end();
});
// A WebSocket that answers a text with the same text; texts here are short.
server.on('upgrade', (q, line) => {
  const accept = createHash('sha1').update(q.headers['sec-websocket-key'] + '258EAFA5-E914-47DA-95CA-C5AB0DC85B11').digest('base64');
  line.write(`HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: ${accept}\r\n\r\n`);
  let got = Buffer.alloc(0);
  line.on('error', () => {});
  line.on('data', d => {
    got = Buffer.concat([got, d]);
    while (got.length >= 6 && got.length >= 6 + (got[1] & 127)) {
      const len = got[1] & 127, mask = got.subarray(2, 6), text = got.subarray(6, 6 + len).map((b, i) => b ^ mask[i % 4]);
      if ((got[0] & 15) === 1) line.write(Buffer.concat([Buffer.from([0x81, len]), text]));
      if ((got[0] & 15) === 8) line.end(Buffer.from([0x88, 0]));
      got = got.subarray(6 + len);
    }
  });
});
await new Promise(r => server.listen(0, '127.0.0.1', r));
const browser = await launch(program);

async function main() {
  const { js, key, mouse } = browser;
  let was;
  /// Waits until field `i` of the title is `value`.
  const told = async (i, value) => {
    for (let n = 0; n < 60; n++) {
      was = (await js('document.title')).split('|');
      if (was[i] === value) return;
      await pause(50);
    }
    assert.fail(`field ${i} is not "${value}": ${was.join('|')}; ${await js('document.body.innerText')}`);
  };
  const click = async (x, y) => {
    for (const type of ['mouseMoved', 'mousePressed', 'mouseReleased']) await mouse(type, { x, y });
  };
  const type = async s => { for (const c of s) await key(c, { text: c, code: '' }); };
  const ctrl = letter => key(letter, { mods: 2, code: 'Key' + letter.toUpperCase() });

  await browser.resize(900, 700);
  await browser.open(`http://127.0.0.1:${server.address().port}/`);
  await told(4, '3'); // the timer
  await told(6, '900x700');
  // Sent before the connection was open.
  await told(7, 'true early');
  await told(8, '0');
  assert(await js('document.documentElement.scrollHeight <= innerHeight'), 'the page itself does not scroll');

  await mouse('mouseMoved', { x: 60, y: 40 });
  assert.equal(await js(`document.getElementById('window').style.cursor`), 'text');

  // Text: typing, all of it selected and replaced, undone, pasted.
  await click(60, 40);
  await type('aя');
  await told(0, 'aя');
  await ctrl('a');
  await type('b');
  await told(0, 'b');
  await ctrl('z');
  await told(0, 'aя');
  await key('ArrowRight'); // the undone text is selected, as in a native window
  await js(`(() => { const e = new Event('paste', { bubbles: true, cancelable: true }); Object.defineProperty(e, 'clipboardData', { value: { getData: () => ' ✓' } }); document.activeElement.dispatchEvent(e); })()`);
  await told(0, 'aя ✓');
  // Text from an input method: shown while composed, one word at the end.
  await js(`(() => { const t = document.activeElement, e = (n, data) => t.dispatchEvent(new CompositionEvent(n, { data })); e('compositionstart', ''); e('compositionupdate', 'に'); e('compositionend', '日'); })()`);
  await told(0, 'aя ✓日');

  // The mouse, the network, the keys of the window.
  await click(60, 100);
  await told(1, '1');
  await told(3, '201 salom');
  await told(7, 'true да 1');
  assert.equal(asked, 'POST weft да');
  await key('F5');
  await told(2, 'F5;');

  // The wheel, then the picture itself: the red button and a letter of the third font.
  await js(`document.querySelector('canvas').dispatchEvent(new WheelEvent('wheel', { clientX: 60, clientY: 200, deltaY: 100, bubbles: true, cancelable: true }))`);
  await told(5, '100');
  const pixel = (x, y) => js(`[...document.querySelector('canvas').getContext('2d').getImageData(${x}*devicePixelRatio, ${y}*devicePixelRatio, 1, 1).data].join()`);
  assert.equal(await pixel(60, 100), '192,32,32,255');
  // Letters that only the browser has: one color, and emoji in their own. Which fonts there are
  // differs, but something is always drawn.
  const colors = (x, y, w, h) => js(`(() => { const d = document.querySelector('canvas').getContext('2d').getImageData(${x}, ${y}, ${w}, ${h}).data, all = new Set(); for (let i = 0; i < d.length; i += 4) all.add(d.slice(i, i + 3).join()); return all.size; })()`);
  assert(await colors(300, 20, 90, 60) > 5, 'Chinese letters');
  assert(await colors(390, 20, 150, 60) > 5, 'Arabic letters');

  // Files: chosen by the reader, read by the program and given back.
  await js(`HTMLInputElement.prototype.click = function () { window.accept = this.accept + this.multiple; const d = new DataTransfer(); d.items.add(new File(['salom ✓'], 'бир.txt')); d.items.add(new File([''], 'b.txt')); this.files = d.files; this.dispatchEvent(new Event('change')); };
    HTMLAnchorElement.prototype.click = function () { fetch(this.href).then(r => r.text()).then(t => { window.saved = this.download + ': ' + t; }); };`);
  await click(180, 100);
  await told(9, 'бир.txt b.txt');
  for (let n = 0; n < 40 && !(await js('window.saved')); n++) await pause(50);
  assert.equal(await js('window.saved'), 'copy of бир.txt: salom ✓');
  assert.equal(await js('window.accept'), '.txttrue');

  // The mirror of the picture, for screen readers and for the search of the browser.
  const named = (role, name) => `[...document.querySelectorAll('#mirror [role=${role}], #mirror [type=range]')].find(e => (e.ariaLabel || e.textContent) === '${name}')`;
  const until = async (code, why) => {
    for (let n = 0; n < 60; n++) {
      if (await js(code)) return;
      await pause(50);
    }
    assert.fail(`${why}: ${await js('document.querySelector("#mirror").outerHTML')}`);
  };
  const mirrored = (role, name, more = 'true') => until(`(() => { const e = ${named(role, name)}; return !!e && ${more}; })()`, `${role} "${name}" ${more}`);
  await mirrored('button', 'Подробнее', `e.getBoundingClientRect().x === 240`);
  await mirrored('button', 'Открыть файлы');
  // `accessibleName` is before the tooltip and the text, and follows what it is bound to.
  await mirrored('button', 'Нажато 1', `e.ariaDescription === 'Считает нажатия'`);
  await mirrored('textbox', 'Имя', `e.textContent.startsWith('aя') && e.ariaMultiLine === 'false'`);
  await mirrored('checkbox', 'Согласен', `e.ariaChecked === 'false'`);
  await js(`${named('checkbox', 'Согласен')}.click()`);
  await told(10, 'true 0 -1 0');
  await mirrored('checkbox', 'Согласен', `e.ariaChecked === 'true' && document.activeElement === e`);
  await mirrored('button', 'Подробнее о согласии', `e.textContent === 'Подробнее'`);
  await js(`(() => { const e = ${named('slider', 'Громкость')}; e.value = 7; e.dispatchEvent(new Event('input', { bubbles: true })); })()`);
  await told(10, 'true 7 -1 0');
  await js(`${named('combobox', 'Размер')}.click()`);
  await mirrored('option', 'большой');
  await key('ArrowDown');
  await mirrored('combobox', 'Размер', `document.getElementById(e.getAttribute('aria-activedescendant'))?.textContent === 'малый'`);
  await js(`${named('option', 'большой')}.click()`);
  await told(10, 'true 7 1 0');
  await js(`${named('tab', 'Два')}.click()`);
  await told(10, 'true 7 1 1');
  await mirrored('tabpanel', 'Два', `e.textContent === 'вторая вкладка'`);

  // The keyboard moves the focus of the page too, and a field tells its name where text is typed.
  await js(`${named('checkbox', 'Согласен')}.focus()`);
  await key('Tab');
  await mirrored('combobox', 'Размер', 'document.activeElement === e');
  await key('Tab');
  await until(`(e => e.type === 'textarea' && e.ariaLabel === 'Заметка' && e.ariaMultiLine === 'true' && e.ariaDescription === 'две\\nстроки' && !e.ariaHidden)(document.activeElement)`, 'the area');
  await js(`${named('textbox', 'Имя')}.focus()`);
  await until(`document.activeElement.type === 'textarea' && document.activeElement.ariaLabel === 'Имя'`, 'the field');
  await type('z');
  await told(0, 'aя ✓日z');

  // A selection held past the edge scrolls the field to its end; Shift and a press select too.
  await ctrl('a');
  await type('one two three four five six seven eight nine ten eleven');
  await key('Home');
  await mouse('mousePressed', { x: 31, y: 40 });
  await mouse('mouseMoved', { x: 320, y: 40 });
  await pause(1500);
  await mouse('mouseReleased', { x: 320, y: 40 });
  await type('x');
  await told(0, 'x');
  await type('yz');
  await click(31, 40);
  await mouse('mousePressed', { x: 200, y: 40, modifiers: 8 });
  await mouse('mouseReleased', { x: 200, y: 40, modifiers: 8 });
  await type('q');
  await told(0, 'q');

  // Only what can be seen is there: a list shows its part, an open dialog covers the rest.
  // From a field that is being typed in, `find` of Firefox does not leave it.
  const found = text => js(`(document.activeElement.blur(), getSelection().removeAllRanges(), window.find('${text}'))`);
  assert(await found('日本'), 'a text is found');
  assert(await found('✓ 5'), 'a row in sight is found');
  assert(!await found('✓ 39'), 'a row out of sight is not');
  await js(`${named('button', 'Подробнее о согласии')}.click()`);
  await mirrored('dialog', 'Окно поверх всего', `e.ariaModal === 'true' && document.querySelectorAll('#mirror [role=button]').length === 1`);
  await js(`${named('button', 'Закрыть')}.click()`);
  await mirrored('button', 'Подробнее о согласии');
  assert(await js('document.documentElement.scrollHeight <= innerHeight'), 'the mirror does not scroll the page');
  assert.equal(await js('document.elementFromPoint(250, 180).tagName'), 'CANVAS');
  assert.equal(await js('document.querySelectorAll("#mirror input, #mirror [role]").length'), await js('new Set([...document.querySelectorAll("#mirror input, #mirror [role]")].map(e => e.id)).size'));

  // The next visit finds what was marked to stay.
  await browser.open(`http://127.0.0.1:${server.address().port}/`);
  await told(8, '1');
  await told(1, '0');

  // A page narrower than the program allows scrolls instead.
  await browser.resize(460, 600);
  await told(6, '500x600');
  assert.deepEqual(await browser.errors(), []);
  console.log('program in the browser: ok');
}

try {
  await main();
} finally {
  await browser.close();
  server.close();
  server.closeAllConnections();
}

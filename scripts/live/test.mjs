// Drives a page of `weft build --web --live` in a real browser with real keys:
//   node scripts/live/test.mjs page.html [chrome | geckodriver | WebKitWebDriver]
import { resolve } from 'node:path';
import assert from 'node:assert/strict';
import { launch } from './browser.mjs';

const [page, program = 'google-chrome'] = process.argv.slice(2);
const pause = ms => new Promise(r => setTimeout(r, ms));
const browser = await launch(program);

async function main() {
  const { js, key } = browser;
  const type = async s => { for (const c of s) await key(c, { text: c, code: '' }); };
  const text = () => js('document.getElementById("app").innerText');
  const has = async (s, why = s) => assert((await text()).includes(s), `${why}\n--- page:\n${await text()}`);
  const active = () => js('(e => e.placeholder || e.innerText || e.type || e.nodeName)(document.activeElement)');
  const log = () => js('document.querySelector("#app>div>div").textContent');
  const button = s => `[...document.querySelectorAll("button")].find(b=>b.innerText===${JSON.stringify(s)})`;

  await browser.resize(1300, 800);
  await browser.open('file://' + resolve(page));
  await pause(700);
  await has('a < b & ann', 'letters of HTML are shown as they are');

  // Typing keeps the caret and the element itself.
  await key('Tab');
  await js('window.box=document.activeElement;box.setSelectionRange(1,1)');
  await type('XY');
  await has('a < b & aXYnn');
  assert(await js('box===document.activeElement&&box.selectionStart===3'), 'the caret stays');
  await key('Enter');
  assert.equal(await log(), 'eaXnn;eaXYnn;ok aXYnn;');
  await key('ArrowDown');
  await key('Tab');
  await type('hi');
  await has('free=hi', 'text of an input without a binding');
  assert((await log()).endsWith('Down;'));

  // Space and Enter press what has the focus, and it stays there.
  await key('Tab');
  await key(' ');
  await has('is on');
  await key('Enter');
  await has('is off');
  assert.equal(await active(), 'checkbox');
  await key('Tab');
  await key('Enter');
  await key(' ');
  assert((await log()).endsWith('rect;rect;'), 'a clickable rectangle hears keys: ' + await log());

  // A disabled button is passed over; the dialog takes the focus, keeps it and gives it back.
  await key('Tab');
  assert.equal(await active(), 'ask');
  await key('Enter');
  assert(await js('document.activeElement.className==="w-dlg"'));
  await key('Tab');
  assert.equal(await active(), 'in dialog');
  await key('Tab');
  assert.equal(await active(), 'close');
  await key('Tab');
  assert.equal(await active(), 'in dialog', 'Tab goes round');
  await key('Tab', { mods: 8 });
  assert.equal(await active(), 'close');
  await key('Enter');
  assert.equal(await active(), 'ask', 'the focus comes back');
  assert.equal(await js('document.querySelector(".w-dlg")'), null);

  // Escape, function keys and Ctrl, by the place of the key.
  await key('Escape');
  assert.equal(await active(), await js('document.body.innerText'), 'Escape drops the focus');
  await key('Escape');
  await key('F5', { mods: 8 });
  await key('ы', { mods: 2, code: 'KeyS' });
  assert((await log()).endsWith('Escape;Shift+F5;Ctrl+S;'), await log());

  // Other controls.
  await has('radio true false');
  await js('document.querySelectorAll("input[type=radio]")[1].click()');
  await has('radio false true');
  await js('document.querySelector("select").focus()');
  assert.equal(await js('document.querySelector("select").selectedOptions[0].text'), 'choose');
  await type('y');
  assert((await log()).endsWith('pick1y;'), await log());
  assert.equal(await js('document.querySelector("select").selectedOptions[0].text'), 'y');
  await js('document.querySelector("input[type=range]").focus()');
  await key('ArrowRight');
  assert((await log()).endsWith('moved;'));

  // A row that goes away fades where it was, the others stay the same elements.
  await js(`window.three=${button('del three')};${button('del two')}.click()`);
  await pause(150);
  const dim = `+getComputedStyle(${button('del two')}.parentNode).opacity`;
  const o = await js(dim);
  assert(o > 0.1 && o < 0.9, 'fading: ' + o);
  assert(await js(`${button('del two')}.parentNode.inert`), 'it takes no more clicks');
  assert(await js(`three===${button('del three')}`));
  await pause(350);
  assert.equal(await js(`${button('del two')}===undefined`), true, 'gone');
  await js(`${button('again')}.click()`);
  await pause(60);
  const y = await js(`getComputedStyle(${button('del two')}.parentNode).transform`);
  assert.match(y, /^matrix/, 'slides in');
  assert.equal(await js(`getComputedStyle(${button('del one')}.parentNode).transform`), 'none');
  await pause(300);
  assert.deepEqual(await js('[...document.querySelectorAll("button")].map(b=>b.innerText).filter(t=>/del/.test(t))'),
    ['del one', 'del two', 'del three']);
  // Back before it has gone: one row, not two.
  await js(`${button('del one')}.click();${button('again')}.click()`);
  await pause(400);
  assert.equal(await js('[...document.querySelectorAll("button")].filter(b=>b.innerText==="del one").length'), 1);
  assert(await js(`!${button('del one')}.parentNode.inert`));

  // `animate` eases, because the element is the same.
  await js('document.querySelector("input[type=checkbox]").click()');
  await pause(120);
  const c = await js('getComputedStyle([...document.querySelectorAll("#app>div>div")].find(d=>d.style.transition)).backgroundColor');
  assert(!['rgb(255, 0, 0)', 'rgb(0, 0, 255)'].includes(c), 'half way: ' + c);

  // What elements write themselves; each row has its own.
  await js('window.draws=0;const _v=V;V=()=>{draws++;return _v()}');
  const draws = () => js('(n=>{draws=0;return n})(draws)');
  const at = async (what, dx = 0.5) => JSON.parse(await js(
    `(r=>JSON.stringify({x:r.x+r.width*${dx},y:r.y+r.height/2}))((${what}).getBoundingClientRect())`));
  const mouse = async (type, p) => {
    await browser.mouse(type, p);
    await pause(40);
  };
  const row = i => `${button('x' + i)}.parentNode.parentNode`;
  const rows = () => js('[...document.querySelectorAll("#app .w-text")].map(e=>e.innerText).filter(t=>/^\\[/.test(t)).join("")');
  const colors = () => js('[0,1,2].map(i=>[...document.querySelectorAll("button")].find(b=>b.innerText==="x"+i))'
    + '.map(b=>getComputedStyle(b.parentNode.parentNode).backgroundColor==="rgb(0, 255, 0)").join()');
  assert.equal(await rows(), '[0  300][1  300][2  300]');
  await mouse('mouseMoved', await at(row(1), 0.9));
  assert.equal(await rows(), '[0  300][1 over  300][2  300]', 'only one of two equal rows');
  assert.equal(await colors(), 'false,true,false');
  assert.equal(await draws(), 1, 'one picture for the pointer');
  await mouse('mouseMoved', await at(row(1), 0.95));
  assert.equal(await draws(), 0, 'nothing is drawn while the pointer moves inside');
  await mouse('mousePressed', await at(row(1), 0.95));
  await mouse('mouseReleased', await at(row(1), 0.95));
  assert((await log()).endsWith('row1true;'), 'a handler sees it too: ' + await log());
  await mouse('mouseMoved', await at(button('x2')));
  assert.equal(await colors(), 'false,false,false', 'a button in a row takes the pointer from it');
  await mouse('mouseMoved', await at(row(2), 0.99));
  assert.equal(await colors(), 'false,false,true');
  await js('document.querySelectorAll("#app input[type=text]")[4].focus()');
  await type('abc');
  assert.equal(await rows(), '[0  300][1  300][2 over typing abc 300]');
  await js(`${button('x0')}.click()`);
  await pause(300); // WebKit takes its time to see what is under the pointer now
  assert.equal(await rows(), '[0 typing  300]', 'the text belongs to the place, as in the native build');
  await mouse('mouseMoved', { x: 5, y: 790 });
  assert.equal(await rows(), '[0 typing  300]');

  // Pressed as long as the button is held, also away from it.
  await mouse('mousePressed', await at(button('up')));
  await has('down');
  await has('focus true');
  await mouse('mouseMoved', { x: 5, y: 790 });
  await has('down');
  await mouse('mouseReleased', { x: 5, y: 790 });
  await has('up\n');

  // Sizes after layout, and rules that follow the state.
  const half = () => js('(e=>[e.offsetWidth,e.firstChild.offsetWidth,getComputedStyle(e).opacity,getComputedStyle(e).borderRadius].join(" "))'
    + `(${button('up')}.nextSibling)`);
  assert.equal(await half(), '200 100 1 0px');
  await js(`${button('up')}.click()`);
  await has('half 280');
  assert.equal(await half(), '280 140 0.5 5px');
  await js(`${button('up')}.nextSibling.style.width="100px"`);
  await pause(100);
  await has('half 280', 'a size that came by itself is seen and the program has its way');

  // Scrolling, by the user and by the program.
  const list = 'document.querySelector(".w-list")';
  assert.equal(await js(`${list}.firstChild.offsetHeight`), 20);
  await has('view 30');
  await js(`${list}.scrollTop=90`);
  await pause(100);
  await has('y 90/90');
  await js(`${button('to top')}.click()`);
  await has('y 0/0');
  await has('view 160', 'not further than the end');
  assert.equal(await js(`${list}.scrollTop`), 0);

  // A signal of a component, a property without a value, a text that a handler writes.
  await has('note 2');
  await js(`${button('pick')}.click();${button('write')}.click();${button('write')}.click()`);
  assert((await log()).endsWith('picked it0;'), await log());
  await has('written 3');

  // Each row has its own state. It starts with the item and belongs to the place, not to the item.
  const cards = () => js('[...document.querySelectorAll("#app .w-text")].map(e=>e.innerText).filter(t=>/^</.test(t)).join("")');
  const click = async s => { await js(`${button(s)}.click()`); };
  assert.equal(await cards(), '<a false 0 hi a false 0 true><b true 0 hi b false 0 true><c false 0 hi c false 0 true>');
  await click('card a');
  await click('card c');
  await click('card c');
  // WebKit selects all the text of a field that gets the focus.
  await js(`(e=>{e.focus();e.setSelectionRange(0,0)})(${button("card b")}.nextSibling)`);
  await type('X');
  await js(`${button('card c')}.parentNode.querySelector("input[type=checkbox]").click()`);
  await click('T1b');
  await has('second b');
  assert.equal(await cards(), '<a true 1 hi a false 0 true><b true 0 Xhi b false 1 true><c false 2 hi c true 0 true>');
  assert.equal(await js('[...document.querySelectorAll(".w-tab[aria-selected=true]")].map(t=>t.innerText).join()'), 'T0a,T1b,T0c');
  // A loop in a loop.
  await click('a1=0');
  await click('a1=1');
  await click('c0=0');
  const cells = () => js('[...document.querySelectorAll("button")].map(b=>b.innerText).filter(t=>/^.[01]=/.test(t)).join()');
  assert.equal(await cells(), 'a0=0,a1=2,c0=1,c1=0');
  await click('turn');
  assert.equal(await cards(), '<c true 1 hi a false 0 true><b true 0 Xhi b false 1 true><a false 2 hi c true 0 true>');
  assert.equal(await cells(), 'c0=0,c1=2,a0=1,a1=0');
  // The last place goes, and its state with it.
  await click('drop a');
  assert.equal(await cards(), '<c true 1 hi a false 0 true><b true 0 Xhi b false 1 true>');
  const kept = () => js('Object.keys(S).filter(k=>/^[^:]*:2/.test(k)&&!/hovered|actual|focused/.test(k)&&cardIds.has(parseInt(k))).join()');
  await js(`window.cardIds=new Set(Object.keys(S).filter(k=>/[.]hits:/.test(k)).map(k=>parseInt(k)))`);
  assert.equal(await kept(), '');
  await click('all cards');
  await has('<c false 0 hi c false 0 false>', 'a new row starts anew');
  await pause(250);
  await has('<c false 0 hi c false 0 true>', 'and so does its timer');

  // A long list: only what is in view is in the page, but the bar is as long as all of it.
  const long = '[...document.querySelectorAll(".w-list")][1]';
  const inView = async () => {
    const [first, last, n] = await js(`(l=>{const r=l.getBoundingClientRect(),b=[...l.querySelectorAll("button")];`
      + `const s=b.filter(x=>{const q=x.getBoundingClientRect();return q.bottom>r.top&&q.top<r.bottom}).map(x=>x.innerText);`
      + `return [s[0],s.at(-1),b.length]})(${long})`);
    assert(n < 50, 'rows in the page: ' + n);
    return first + '..' + last;
  };
  const scroll = async y => { await js(`${long}.scrollTop=${y}`); await pause(80); };
  assert.equal(await js(`${long}.scrollHeight`), 1000 * 32 - 2);
  assert.equal(await inView(), 'line 0..line 3');
  await click('line 2');
  await js(`${button('line 2 open')}.nextSibling.focus()`);
  await type('mine');
  await js(`${button('line 1')}.parentNode.lastChild.focus()`);
  await type('Z');
  await js(`window.typing=document.activeElement`);
  await scroll(16000);
  assert.equal(await inView(), 'line 500..line 503');
  assert(await js('typing===document.activeElement'), 'the row with the focus stays');
  assert.equal(await js(`${long}.scrollHeight`), 1000 * 32 - 2);
  assert.equal(await js(`${long}.scrollTop`), 16000);
  await js('document.activeElement.blur()');
  assert.equal(await js(`${button('line 2 open')}===undefined`), true);
  await scroll(1e6);
  assert.equal(await inView(), 'line 996..line 999');
  await scroll(0);
  assert.equal(await inView(), 'line 0..line 3');
  assert.equal(await js(`${button('line 2 open')}.nextSibling.value`), 'mine', 'a row keeps its state out of view');
  assert.match(await js(`${button('line 1')}.parentNode.lastChild.value`), /Z/, 'also what only the browser knows');
  await scroll(16000);
  await click('few lines');
  await pause(80);
  assert.equal(await js(`${long}.querySelectorAll("button").length`), 5);
  assert(await js(`${long}.scrollHeight`) < 6 * 32);

  // `on...Changed`: after the start, in a branch once shown, for each row, and once again when the
  // handler itself changes the property.
  await has('news  open false', 'what there is at the start is no change');
  await click('count');
  await has('news count1;count2; ');
  await click('half');
  await click('half');
  await js('S[Object.keys(S).find(k=>/[.]news$/.test(k))]="";R()');
  await click('rename');
  await has('news row 1k; ');
  await js(`${button('rename')}.parentNode.querySelector("input[type=text]").focus()`);
  await type('hi');
  await has('news row 1k;said h;said hi; ');
  // The other button of a group hears that it is off.
  await js('S[Object.keys(S).find(k=>/[.]news$/.test(k))]="";R()');
  await js('[...document.querySelectorAll("label")].find(l=>l.innerText==="two").click()');
  await has('news one false;two true; ');
  // The list of a ComboBox says that it is open.
  await js('window.combo=[...document.querySelectorAll("select")].pop();combo.scrollIntoView({inline:"center"})');
  const [cx, cy] = await js('(r=>[r.x+r.width/2,r.y+r.height/2])(combo.getBoundingClientRect())');
  for (const t of ['mouseMoved', 'mousePressed', 'mouseReleased']) await browser.mouse(t, { x: Math.round(cx), y: Math.round(cy) });
  await pause(200);
  await has(' open true');
  await key('Escape');
  await pause(200);
  await has(' open false');
  // Lines between the rows of a ListView, not after the last; `separators: false` has none.
  const lines = n => js(`[...[...document.querySelectorAll(".w-scr")].at(-${n}).children].map(r=>getComputedStyle(r,"::after").content!=="none").join()`);
  assert.equal(await lines(2), 'true,false');
  assert.equal(await lines(1), 'false,false');
  await click('half');
  assert.equal(await lines(1), 'true,false');

  // CodeEditor: Tab indents, Enter keeps the indent, Ctrl+/ comments, a click beside the lines tells.
  const code = () => js('document.querySelector("[data-code]").value');
  const pick = (a, b) => js(`document.querySelector("[data-code]").setSelectionRange(${a},${b})`);
  await click('to 4');
  await pause(80);
  await has('at 4:');
  await js('document.querySelector("[data-code]").focus()');
  await pick(10, 10);
  await pause(80);
  await has('at 2:6');
  await key('Enter');
  await type('c');
  assert.equal(await code(), 'if a\n\tb();\n\tc\nend\n// end');
  await pick(0, 7);
  await key('Tab');
  assert.equal(await code(), '\tif a\n\t\tb();\n\tc\nend\n// end');
  await key('Tab', { mods: 8 });
  await key('/', { mods: 2, code: 'Slash' });
  assert.match(await code(), /^\/\/ if a\n\t?\/\/ ?\t?b\(\);\n\tc/);
  const [left, up] = await js('(r=>[r.x,r.y])(document.querySelector(".w-code").getBoundingClientRect())');
  const high = await js('parseFloat(getComputedStyle(document.querySelector("[data-code]")).lineHeight)');
  for (const t of ['mouseMoved', 'mousePressed', 'mouseReleased']) await browser.mouse(t, { x: left + 8, y: up + high * 2.5 });
  await has('gutter 3');

  // `tooltip`, `animations` and `font.mono`.
  assert.equal(await js(`${button('lively')}.title`), 'less "motion" <now>');
  assert.equal(await js(`${button('lively')}.ariaLabel`), 'the "motion" <button>');
  const names = '["Agree", "Done", "Loading", "Part"].map(n => (e => e && (e.role || e.type))(document.querySelector(`[aria-label="${n}"]`)))';
  assert.deepEqual(await js(names), ['checkbox', 'img', 'progressbar', 'group']);
  await click('lively');
  await has('calm');
  assert.equal(await js(`${button('calm')}.hasAttribute("title") || ${button('calm')}.hasAttribute("aria-label")`), false);
  assert.equal(await js('document.getAnimations().length'), 0, 'nothing moves');
  const mono = '[...document.querySelectorAll(".w-text")].find(t=>t.textContent==="iii")';
  assert.match(await js(`getComputedStyle(${mono}).fontFamily`), /mono/i);

  // Two shadows, around the box and then inside it.
  const relief = (t) => js(`getComputedStyle(${button(t)}.parentElement).boxShadow`);
  assert.equal(await relief('raised'), 'rgb(180, 190, 210) 4px 4px 10px 0px, rgb(255, 255, 255) -3px 0px 8px 0px');
  await click('raised');
  assert.equal((await relief('sunk')).match(/inset/g)?.length, 2);

  // `selectable`: a drag selects, and only a click without it presses the card.
  const card = '[...document.querySelectorAll(".w-sel")][0]';
  const drag = async (from, to) => {
    const [x, y] = await js(`(r=>[r.x,r.y+r.height/2])(${card}.getBoundingClientRect())`);
    for (const [t, dx] of [['mouseMoved', from], ['mousePressed', from], ['mouseMoved', to], ['mouseReleased', to]]) {
      await browser.mouse(t, { x: x + dx, y });
    }
    await pause(80);
  };
  assert.equal(await js(`getComputedStyle(${card}).userSelect`), 'text');
  await drag(0, 100);
  assert.equal(await js('getSelection().toString().trim()'), 'card 0');
  await has('card 0', 'a selection is not a click');
  await drag(5, 5);
  await has('card 1');

  assert.deepEqual(await browser.errors(), []);
  console.log('live page: ok');
}

try {
  await main();
} finally {
  await browser.close();
}

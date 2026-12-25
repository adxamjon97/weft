#!/usr/bin/env python3
"""Generate a dark, syntax-highlighted HTML showcase of the example programs that
introduced new Weft syntax (one card per language stage, code beside its render).

Usage:  python3 scripts/gen_showcase.py [OUT_HTML]
Default OUT_HTML: docs/examples-showcase.html

Renders each example with `cargo run -p weft-ui-cli -- render` into a temp dir and
embeds the PNGs as base64, so the result is a single self-contained file.
Keep this in step with new syntax stages, like the architecture diagram.
"""
import base64, html, json, os, subprocess, sys, tempfile

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
EXROOT = os.path.join(ROOT, "examples")
OUT = sys.argv[1] if len(sys.argv) > 1 else os.path.join(ROOT, "docs", "examples-showcase.html")

# (version, title, one-line Uzbek description, [example stems], {stem: overrides})
STAGES = [
    ("0.2.40", "Maps", "Kalit–qiymat jadvali: map&lt;V&gt;, [kalit] bilan o'qish, .length.", ["map_demo"]),
    ("0.2.41", "Models", "Nomli yozuvlar: model User { ... } — maydonlar va turlar.", ["model_demo"]),
    ("0.2.42", "JSON", "toJson / fromJson — model ↔ JSON, o'z parseri bilan.", ["json_demo"]),
    ("0.2.43", "Dialog", "Modal oyna: open rost bo'lsa skrim bilan ustida ko'rsatiladi.", ["dialog_demo"]),
    ("0.2.44", "Navigation", "Navigator + Screen: route bo'yicha bitta ekran ko'rsatiladi.", ["nav_demo"]),
    ("0.2.45", "Animation", "animate &lt;xossa&gt;: &lt;ms&gt; — vizual xossaning silliq o'tishi.", ["anim_demo"]),
    ("0.2.46–0.2.48", "HTTP", "Http: serverdan ma'lumot (url/method/body/headers), fromJson bilan o'qish.", ["http_demo", "http_list"]),
    ("0.2.49", "Timer", "Timer: running rost bo'lsa har interval ms da onTick — soat, polling, animatsiya.", ["timer_demo"]),
    ("0.2.50", "for ... if", "Siklda filtr: for x in list if <shart> — faqat shartga mos elementlar chiziladi.", ["filter_demo"]),
    ("0.2.51", "@persist", "@persist property — qiymat saqlanadi va keyingi ochilganda tiklanadi (fayl / localStorage).", ["persist_demo"]),
    ("0.2.52", "Ro'yxat funksiyalari", "sum / avg / sorted / reversed / join — ro'yxat ustida hisob va qayta tartiblash.", ["list_demo"]),
    ("0.2.55", "range", "range(start, end, step) — sanoqli sikllar: for i in range(5) (reyting, setka).", ["range_demo"]),
    ("0.2.56–0.2.57", "Matn & ro'yxat funksiyalari", "split / replace / substring / repeat / startsWith / ceil va len / first / last.", ["text_pack_demo"]),
    ("0.2.58", "Gradient", "Rectangle gradient.from / gradient.to / gradient.angle — chiziqli gradient to'ldirish (native + web).", ["gradient_demo"]),
    ("0.2.59", "Soya (shadow)", "Rectangle shadow.color / shadow.blur / shadow.x / shadow.y — kartochka soyasi; gradient bilan 'glow'.", ["shadow_demo"]),
    ("0.2.60", "Window gradient", "Window gradient.from / to / angle — butun oyna foni (hero / splash ekran).", ["hero_demo"]),
    ("0.2.61", "Komponent slotlari", "Slot {} — komponent ichida instance bolalari joylashadigan joy (header/footer orasida).", ["slot_demo"]),
    ("0.2.62", "Global store", "store App { property ... } — butun ilova bo'ylab umumiy reaktiv holat; har joydan App.prop.", ["store_demo"]),
    ("0.2.63", "Qalin & kursiv", "font.bold va font.italic — Text uchun qalin va kursiv uslublar (native + web).", ["text_style_demo"]),
    ("0.2.67", "Platforma shartlari", "platform windows/android/desktop/web { } — build maqsadiga qarab faqat mos shox qoladi (render = desktop).", ["platform_demo"]),
    ("0.2.64", "Ko'p-rangli gradient", "gradient.stops: [...] — 3+ rangdan iborat, teng taqsimlangan gradient.", ["gradient_stops_demo"]),
    ("0.2.68", "Easing egri chiziqlari", "animate opacity: 200 easeOut — linear / easeIn / easeOut / easeInOut o'tish tezligi.", ["easing_demo"]),
    ("0.2.69", "Qatorga o'tish (wrap)", "Row { wrap: true } — joy yetmasa bolalar keyingi qatorga o'tadi (tugmalar, teglar).", ["wrap_demo"]),
    ("0.2.70", "Rang funksiyalari", "lighten / darken / alpha / mix — asos rangdan hosilalar (hover, mavzular).", ["color_demo"]),
    ("0.2.71", "Tipografiya", "font.letterSpacing va font.lineHeight — harf va qator oraliqlari (px).", ["typography_demo"]),
    ("0.2.72", "maxLines + ellipsis", "Text { maxLines: 2 } — matn N qatorga cheklanadi va \"…\" bilan qisqaradi.", ["maxlines_demo"]),
    ("0.2.73", "Burchak radiusi", "radius.topLeft / topRight / bottomLeft / bottomRight — har bir burchak alohida.", ["corners_demo"]),
    ("0.2.74", "Yumaloq rasm", "Image { radius } — yumaloq avatar va burchagi yumaloq miniatyura.", ["image_radius_demo"]),
    ("0.2.75", "aspectRatio", "aspectRatio: 1.777 — eni/bo'yi nisbati, yetishmagan tomonni taffy hisoblaydi.", ["aspect_demo"]),
    ("0.2.76", "clip: true", "Bolalarni element (yumaloq) chegarasiga kesish — rasmli kartochka, avatar.", ["clip_demo"]),
    ("0.2.77", "Avatar (foto)", "Weft Kit Avatar endi photo bilan — yumaloq foto yoki bosh harflar.", ["avatar_demo"]),
    ("0.2.78", "Tomon chegarasi", "border.top/right/bottom/left — har tomon alohida (jadval, underline input).", ["border_demo"]),
    ("0.2.80", "TableView", "Jadval: katakda element (status belgisi, tugma), zebra chiziq, qatorni tanlash.", ["table_demo"]),
    ("0.2.80", "TreeView + ro'yxat holati", "Kengayuvchi daraxt; contains/append/without ro'yxat yordamchilari bilan ochish/yopish.", ["tree_demo"]),
    ("0.2.82", "WebSocket", "Jonli ikki tomonlama ulanish: url/send + connected/message, native tungstenite va brauzer WebSocket.", ["websocket_demo"]),
    ("0.2.85", "Enter / exit animatsiyalari", "enter: fade / exit: fade — element paydo bo'lganda silliq kirib keladi, ro'yxatdan olib tashlanganda chiqib ketguncha ushlab turiladi (native retention + web CSS).", ["transitions_demo"]),
]

# Some demos render better in a non-default state (e.g. an open dialog). Map stem -> sed-style
# substitutions applied to a temp copy before rendering.
RENDER_TWEAKS = {
    "dialog_demo": [("property bool confirmOpen: false", "property bool confirmOpen: true")],
    "easing_demo": [("property bool on: false", "property bool on: true")],
}


def render(stem, tmp):
    srcpath = os.path.join(EXROOT, stem + ".weft")
    with open(srcpath, encoding="utf-8") as f:
        src = f.read()
    tweaks = RENDER_TWEAKS.get(stem, [])
    if tweaks:
        for a, b in tweaks:
            src = src.replace(a, b)
        srcpath = os.path.join(tmp, stem + ".weft")
        with open(srcpath, "w", encoding="utf-8") as f:
            f.write(src)
    png = os.path.join(tmp, stem + ".png")
    env = dict(os.environ, CARGO_INCREMENTAL="0")
    subprocess.run(
        ["cargo", "run", "-q", "-p", "weft-ui-cli", "--", "render", srcpath, "-o", png],
        cwd=ROOT, env=env, check=True,
    )
    with open(png, "rb") as f:
        return "data:image/png;base64," + base64.b64encode(f.read()).decode()


def source(stem):
    with open(os.path.join(EXROOT, stem + ".weft"), encoding="utf-8") as f:
        return f.read()


def build():
    tmp = tempfile.mkdtemp(prefix="weft-showcase-")
    cards = []
    for ver, title, desc, files in STAGES:
        blocks = []
        for stem in files:
            code = json.dumps(source(stem))
            img = render(stem, tmp)
            blocks.append(
                '\n        <div class="demo">'
                f'\n          <div class="code"><div class="fname">examples/{stem}.weft</div>'
                f"<pre data-weft='{html.escape(code, quote=True)}'></pre></div>"
                f'\n          <div class="shot"><img alt="{stem}" src="{img}"></div>\n        </div>'
            )
        cards.append(
            f'\n      <section class="card">\n        <div class="head">'
            f'<span class="badge">{ver}</span><h2>{title}</h2></div>'
            f'\n        <p class="desc">{desc}</p>\n        {"".join(blocks)}\n      </section>'
        )
    out = TEMPLATE.replace("__CARDS__", "".join(cards))
    os.makedirs(os.path.dirname(OUT), exist_ok=True)
    with open(OUT, "w", encoding="utf-8") as f:
        f.write(out)
    print(f"wrote {OUT} ({len(out)} bytes)")


TEMPLATE = r'''<!DOCTYPE html>
<html lang="uz"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Weft — yangi sintaksis</title>
<style>
  :root{
    --bg:#0b0f17; --panel:#111827; --panel2:#0d1320; --border:#1f2a3a;
    --fg:#e5e7eb; --muted:#8b98ad; --accent:#60a5fa;
    --t-type:#7ee787; --t-kw:#ff7b72; --t-fn:#d2a8ff; --t-sig:#f2cc60;
    --t-str:#a5d6ff; --t-num:#79c0ff; --t-com:#6b7686; --t-prop:#9cdcfe; --t-interp:#ffa657;
  }
  *{box-sizing:border-box}
  body{margin:0;background:radial-gradient(1200px 600px at 20% -10%,#15213a 0,var(--bg) 55%);
       color:var(--fg);font:15px/1.5 -apple-system,Segoe UI,Roboto,Helvetica,Arial,sans-serif;}
  .wrap{max-width:1080px;margin:0 auto;padding:40px 22px 80px}
  header.top{margin-bottom:34px}
  header.top h1{font-size:30px;margin:0 0 6px;letter-spacing:-.3px}
  header.top .sub{color:var(--muted);font-size:15px}
  header.top .tags{margin-top:14px;display:flex;flex-wrap:wrap;gap:8px}
  header.top .tags span{background:var(--panel);border:1px solid var(--border);color:var(--muted);
       padding:4px 10px;border-radius:999px;font-size:12.5px}
  .card{background:linear-gradient(180deg,var(--panel) 0,var(--panel2) 100%);
        border:1px solid var(--border);border-radius:16px;padding:22px 22px 10px;margin:22px 0;
        box-shadow:0 10px 30px -18px #000;}
  .head{display:flex;align-items:center;gap:12px}
  .head h2{margin:0;font-size:20px}
  .badge{font:600 12px/1 ui-monospace,SFMono-Regular,Menlo,monospace;color:#001;
         background:var(--accent);padding:6px 9px;border-radius:7px}
  .desc{color:var(--muted);margin:10px 0 16px}
  .demo{display:grid;grid-template-columns:1fr 340px;gap:18px;align-items:start;margin-bottom:16px}
  @media(max-width:820px){.demo{grid-template-columns:1fr}}
  .code{background:#070b12;border:1px solid var(--border);border-radius:11px;overflow:hidden}
  .fname{font:600 12px ui-monospace,SFMono-Regular,Menlo,monospace;color:var(--muted);
         padding:9px 14px;border-bottom:1px solid var(--border);background:#0a0f18}
  pre{margin:0;padding:14px 16px;overflow:auto;font:13px/1.65 ui-monospace,SFMono-Regular,Menlo,Consolas,monospace;
      white-space:pre;tab-size:2}
  .shot{background:#0a0f18;border:1px solid var(--border);border-radius:11px;padding:14px;
        display:flex;align-items:center;justify-content:center}
  .shot img{max-width:100%;height:auto;border-radius:6px;box-shadow:0 6px 20px -8px #000;
            image-rendering:-webkit-optimize-contrast}
  .tok-type{color:var(--t-type)} .tok-kw{color:var(--t-kw);font-weight:600}
  .tok-fn{color:var(--t-fn)} .tok-sig{color:var(--t-sig)} .tok-str{color:var(--t-str)}
  .tok-num{color:var(--t-num)} .tok-com{color:var(--t-com);font-style:italic}
  .tok-prop{color:var(--t-prop)} .tok-interp{color:var(--t-interp)}
  footer{color:var(--muted);font-size:13px;margin-top:30px;text-align:center}
</style></head>
<body><div class="wrap">
  <header class="top">
    <h1>Weft — yangi sintaksis</h1>
    <div class="sub">0.2.40–0.2.51 bosqichlarida qo'shilgan til imkoniyatlari, kod va natija bilan.</div>
    <div class="tags"><span>Maps</span><span>Models</span><span>JSON</span><span>Dialog</span><span>Navigation</span><span>Animation</span><span>HTTP</span><span>Timer</span><span>for…if</span><span>@persist</span><span>list fns</span><span>range</span></div>
  </header>
  __CARDS__
  <footer>Weft · declarative UI → Rust · reliz 1 gacha ichki</footer>
</div>
<script>
const KW=new Set(["property","model","component","enum","for","in","signal","if","else","switch","case","animate","return","true","false","import","as","list","map"]);
const FN=new Set(["toJson","fromJson"]);
const PRIM=new Set(["int","string","bool","real","color","void"]);
function esc(s){return s.replace(/&/g,"&amp;").replace(/</g,"&lt;").replace(/>/g,"&gt;");}
function strHTML(s){
  let out="",i=0;
  while(i<s.length){
    if(s[i]==="{"){
      let j=s.indexOf("}",i);
      if(j<0){out+=esc(s.slice(i));break;}
      out+='<span class="tok-interp">'+esc(s.slice(i,j+1))+'</span>';
      i=j+1;
    } else {
      let j=s.indexOf("{",i); if(j<0)j=s.length;
      out+=esc(s.slice(i,j)); i=j;
    }
  }
  return '<span class="tok-str">'+out+'</span>';
}
function highlight(src){
  const re=/(@[A-Za-z]\w*)|(\/\/[^\n]*)|("(?:[^"\\]|\\.)*")|(\b\d+\.?\d*\b)|([A-Za-z_]\w*)|(\s+)|([^\sA-Za-z_])/g;
  let out="",m;
  while((m=re.exec(src))){
    if(m[1]!=null){ out+='<span class="tok-kw">'+esc(m[1])+'</span>'; }
    else if(m[2]!=null){ out+='<span class="tok-com">'+esc(m[2])+'</span>'; }
    else if(m[3]!=null){ out+=strHTML(m[3]); }
    else if(m[4]!=null){ out+='<span class="tok-num">'+esc(m[4])+'</span>'; }
    else if(m[5]!=null){
      const id=m[5];
      let rest=src.slice(re.lastIndex), nc=rest.match(/^\s*(.)/);
      const followedByColon = nc && nc[1]===":" && rest.replace(/^\s*/,"")[1]!==":";
      if(KW.has(id)) out+='<span class="tok-kw">'+id+'</span>';
      else if(FN.has(id)) out+='<span class="tok-fn">'+id+'</span>';
      else if(/^on[A-Z]/.test(id)) out+='<span class="tok-sig">'+id+'</span>';
      else if(/^[A-Z]/.test(id)) out+='<span class="tok-type">'+id+'</span>';
      else if(followedByColon) out+='<span class="tok-prop">'+id+'</span>';
      else if(PRIM.has(id)) out+='<span class="tok-type">'+id+'</span>';
      else out+=esc(id);
    }
    else if(m[6]!=null){ out+=esc(m[6]); }
    else { out+=esc(m[7]); }
  }
  return out;
}
document.querySelectorAll("pre[data-weft]").forEach(function(pre){
  const code=JSON.parse(pre.getAttribute("data-weft"));
  pre.innerHTML=highlight(code);
  pre.removeAttribute("data-weft");
});
</script>
</body></html>'''


if __name__ == "__main__":
    build()

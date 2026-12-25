#!/usr/bin/env python3
"""Rewrite Uzbek text in the new Latin alphabet: o' -> ö, g' -> ğ, sh -> ş, ch -> ç.

Code (``` blocks, `inline`, <code>, <pre>), URLs and HTML tags are left alone, and so are
Latin words that are not Uzbek (shadcn, Weft, hash, ...).
Usage: uz-latin.py file...   (rewrites in place)   or   uz-latin.py - < in > out
"""
import re, sys

KEEP = {"shadcn", "shader", "shaders", "hash", "flash", "push", "fetch", "match", "cache", "sketch",
        "switch", "batch", "patch", "dash", "dashboard", "charts", "chart", "search", "shell", "bash",
        "chrome", "cheat", "english", "nixos", "chat", "chats", "touch", "watch", "branch", "rich", "fish", "zsh",
        "shift", "shot", "shots", "ship", "show", "share", "shared", "scheme", "schema", "chunk", "check"}
APOS = "'‘’ʻʼ`"

def word(w):
    if w.lower() in KEEP or w.lower().rstrip("s") in KEEP:
        return w
    out = w
    for a in APOS:
        out = out.replace("O" + a, "Ö").replace("o" + a, "ö").replace("G" + a, "Ğ").replace("g" + a, "ğ")
    out = re.sub("Sh", "Ş", out); out = re.sub("SH", "Ş", out); out = out.replace("sh", "ş")
    out = re.sub("Ch", "Ç", out); out = re.sub("CH", "Ç", out); out = out.replace("ch", "ç")
    return out

TOKEN = re.compile(r"```.*?```|`[^`\n]*`|<code>.*?</code>|<pre>.*?</pre>|<[^>]+>|https?://\S+|\([^)\s]*\.(?:html|md|png|weft)[^)]*\)|[A-Za-z][A-Za-z" + APOS + r"]*", re.S)

def convert(text):
    def sub(m):
        s = m.group(0)
        if s[0] in "`<(" or s.startswith("http"):
            return s
        return word(s)
    return TOKEN.sub(sub, text)

if __name__ == "__main__":
    if sys.argv[1:] == ["-"]:
        sys.stdout.write(convert(sys.stdin.read()))
    else:
        for f in sys.argv[1:]:
            t = open(f, encoding="utf-8").read()
            open(f, "w", encoding="utf-8").write(convert(t))

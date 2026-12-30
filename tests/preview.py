"""Create the offline day/night comparison from the compiled client's actual ANSI rows."""

import html
import re
import subprocess
import unicodedata
from pathlib import Path

base = Path(__file__).resolve().parents[1]


def preview(mode, scene=""):
    raw = subprocess.check_output(
        [
            base / "agy-ui",
            "--snapshot" + ("=" + scene if scene else ""),
            "--theme",
            mode,
        ],
        text=True,
    )
    rows = []
    background = "#24273a" if mode == "night" else "#dce3da"
    svg = [
        '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 870 600" width="870" height="600">',
        "<title>agy-ui · offline demo</title>",
        f'<rect width="870" height="600" rx="14" fill="{background}"/>',
        '<g font-family="JetBrains Mono, Menlo, Consolas, monospace" font-size="16" xml:space="preserve">',
    ]
    for line in raw.splitlines():
        x, y = 25, 24 + 24 * len(rows)
        runs = []
        bg = "transparent"
        fg = "inherit"
        weight = "400"
        spans = []
        for token in re.split(r"(\x1b\[[\d;]*[Km])", line):
            if token.startswith("\x1b"):
                if token in ("\x1b[0m", "\x1b[22m"):
                    weight = "400"
                elif token == "\x1b[1m":
                    weight = "700"
                elif ";2;" in token:
                    color = "rgb(" + ",".join(token[2:-1].split(";")[2:]) + ")"
                    if token.startswith("\x1b[48"):
                        bg = color
                    else:
                        fg = color
            elif token:
                cols = sum(
                    2 if unicodedata.east_asian_width(c) in ("F", "W") else 1
                    for c in token
                )
                # Some SVG renderers ignore textLength. Draw box cells at exact
                # terminal column boundaries so all four corners still meet.
                if token.startswith(("╭", "╰")) and token.endswith(("╮", "╯")):
                    edge = y + 24 if token.startswith("╭") else y
                    mid = y + 12
                    left, right = x + 5, x + 10 * cols - 5
                    runs.append(
                        f'<path d="M {left} {edge} Q {left} {mid} {left + 10} {mid} '
                        f'H {right - 10} Q {right} {mid} {right} {edge}" '
                        f'fill="none" stroke="{fg}" stroke-width="1.5"/>'
                    )
                elif token == "│":
                    runs.append(
                        f'<path d="M {x+5} {y} v 24" stroke="{fg}" stroke-width="1.5"/>'
                    )
                elif token.strip():
                    runs.append(
                        f'<text x="{x}" y="{y+18}" fill="{fg}" font-weight="{weight}" '
                        f'textLength="{10*cols}" lengthAdjust="spacingAndGlyphs">{html.escape(token)}</text>'
                    )
                x += 10 * cols
                spans.append(
                    f'<span style="color:{fg};font-weight:{weight}">{html.escape(token)}</span>'
                )
        rows.append(f'<div style="background:{bg}">{"".join(spans)}</div>')
        if bg != "transparent":
            svg.append(f'<rect x="25" y="{y}" width="820" height="24" fill="{bg}"/>')
        svg.extend(runs)
    svg.append("</g></svg>")
    (base / "docs").mkdir(exist_ok=True)
    (base / "docs" / f"{scene or mode}.svg").write_text(
        "\n".join(svg) + "\n", encoding="utf-8"
    )
    return '<section class="' + mode + '">' + "\n".join(rows) + "</section>"


doc = (
    """<!doctype html><html lang="zh-Hant"><meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<title>agy-ui · 日夜配色預覽</title>
<style>
*{box-sizing:border-box}body{font:15px -apple-system,BlinkMacSystemFont,sans-serif;margin:0;color:#223431;background:#eff2ed}
main{width:min(1020px,96vw);margin:5vh auto 0}
header,nav{display:flex;align-items:center}header{justify-content:space-between;margin:0 1% 22px}
b{font-size:21px;font-weight:640;letter-spacing:-.04em}small{font:14px -apple-system,BlinkMacSystemFont,sans-serif;opacity:.77}
nav{gap:4px;border:1px solid #70888065;padding:3px;border-radius:12px}
button{font:inherit;background:transparent;color:inherit;border:none;border-radius:9px;cursor:pointer;padding:7px 18px}
button[aria-pressed=true]{background:#2e6558;color:white}
section{padding:2.6% 2%;overflow:auto;background:#dce3da;border-radius:10px;box-shadow:0 6px 30px #21323313;
font:clamp(11px,1.80vw,18px)/1.46 'JetBrainsMono Nerd Font Mono','JetBrains Mono',Menlo,'PingFang TC',monospace;
font-variant-ligatures:none;white-space:normal}
section div{height:1.46em;white-space:pre;min-width:82ch;overflow:clip}
.night,.dark .day{display:none}.dark .night{display:block;background:#24273a}
body.dark{background:#171b27;color:#d9e1f6}.dark button[aria-pressed=true]{background:#8bd5ca;color:#19273a}
p{margin:18px 1%;font-size:14px;opacity:.77;line-height:1.7}code{font-family:Menlo,monospace}
</style>
<main><header><b>agy-ui　<small>終端機預覽</small></b><nav aria-label="配色">
<button type="button" aria-pressed="true">日間</button><button type="button" aria-pressed="false">夜間</button>
</nav></header>"""
    + preview("day")
    + preview("night")
    + """
<p>畫面取自 <code>agy-ui --demo</code> 的離線範例。日間與夜間預覽採用示範背景，實際背景由終端機決定。</p></main>
<script>
const b=Array.from(document.querySelectorAll('button'));
function mode(i){document.body.classList.toggle('dark',!!i);b.forEach((e,j)=>e.setAttribute('aria-pressed',i===j))}
b.forEach((e,i)=>e.onclick=()=>mode(i));mode(matchMedia('(prefers-color-scheme: dark)').matches?1:0);
</script></html>"""
)
assert "\x1b" not in doc
(base / "日夜預覽.html").write_text(doc, encoding="utf-8")

for scene in ["sessions", "code", "diff"]:
    preview("night", scene)

// mermaid の図を描画する（step8）。図のあるノートのページだけが読み込む。
//
// エンジン（mermaid.rs）は ```mermaid のコードブロックを <div class="mermaid">…</div> にして出力する。
// note.html.jinja で mermaid.min.js の後ろに defer で読み込むので、
// ここが実行されるときには HTML の読み込みが終わり、mermaid も定義されている。
"use strict";

// OS がダークモードなら暗い配色で描く（style.css の prefers-color-scheme と合わせる）。
const dark = window.matchMedia("(prefers-color-scheme: dark)").matches;

// startOnLoad: false にして、描画のタイミングを run() で自分で決める
// （読み込み時の自動描画と二重に走らないようにするため）。
mermaid.initialize({ startOnLoad: false, theme: dark ? "dark" : "default" });
mermaid.run({ querySelector: ".mermaid" });

// X の投稿の埋め込みの配色を決める（step10）。埋め込みのあるノートのページだけが読み込む。
//
// エンジン（xpost.rs）は投稿の URL を <blockquote class="twitter-tweet"> にして出力する。
// note.html.jinja で widgets.js より前に defer で読み込むので、
// ここが実行された後で widgets.js が blockquote を読み、iframe の埋め込みに置き換える。
"use strict";

// OS がダークモードなら暗い配色で描く（style.css の prefers-color-scheme・mermaid-init.js と合わせる）。
if (window.matchMedia("(prefers-color-scheme: dark)").matches) {
  for (const post of document.querySelectorAll("blockquote.twitter-tweet")) {
    post.dataset.theme = "dark";
  }
}


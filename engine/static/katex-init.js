// 数式を KaTeX で描画する（step8）。数式のあるノートのページだけが読み込む。
//
// エンジン（math.rs）は数式を次の要素にして出力する。中身は区切り記号を除いた TeX:
//   \(x^2\)  → <span class="math-inline">x^2</span>
//   $$x^2$$  → <span class="math-display">x^2</span>
//
// note.html.jinja で katex.min.js の後ろに defer で読み込むので、
// ここが実行されるときには HTML の読み込みが終わり、katex も定義されている。
"use strict";

document.querySelectorAll(".math-inline, .math-display").forEach((element) => {
  // textContent は HTML のエスケープ（&lt; など）を戻した文字列なので、書いたとおりの TeX になる。
  katex.render(element.textContent, element, {
    // math-display なら、中央寄せの独立した行として描く。
    displayMode: element.classList.contains("math-display"),
    // TeX の書き間違いで例外を投げず、その数式だけ赤字で元の TeX を表示する
    // （1つの誤りで、ページの残りの数式が描画されなくなるのを防ぐ）。
    throwOnError: false,
  });
});

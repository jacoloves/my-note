---
created: 2026-12-12
updated: 2026-12-12
---

# `<script>` の `defer` と `async`

外部スクリプト（`src` のある `<script>`）を、HTML の解析を止めずに読み込むための属性。違いは**いつ実行するか**と**順番が保証されるか**。

| 書き方 | 取得 | 実行のタイミング | 複数あるときの順番 |
|---|---|---|---|
| `<script src>` | その場で（解析を止める） | 取得できたらすぐ（解析を止めたまま） | 書いた順 |
| `<script defer src>` | 解析と並行 | **解析が終わった後、`DOMContentLoaded` の前** | **書いた順** |
| `<script async src>` | 解析と並行 | 取得できたらすぐ（解析の途中のこともある） | 保証なし |
| `<script type="module" src>` | 解析と並行 | 解析が終わった後（**既定で defer と同じ**） | 書いた順 |
| `<script type="module" async src>` | 解析と並行（依存も） | 取得できたらすぐ | 保証なし |

```mermaid
sequenceDiagram
  participant P as HTML の解析
  participant D as defer のスクリプト
  participant A as async のスクリプト
  P->>D: 取得を始める（解析は続く）
  P->>A: 取得を始める（解析は続く）
  A-->>A: 取得できたらすぐ実行（解析を一時停止）
  P->>P: 解析が終わる
  D-->>D: 書いた順に実行
  Note over P: DOMContentLoaded
```

## defer

- 解析が終わってから実行されるので、**ページの要素がすべて揃っている**。`DOMContentLoaded` を待つコードを書かなくてよい。
- 複数の defer スクリプトは、**文書に現れた順に**実行される。ライブラリ → それを使う初期化コード、の順に並べれば、その順で動く。
- defer のスクリプトが読み込み・実行を終えるまで、`DOMContentLoaded` は発火しない。

## async

- 取得が終わった時点で実行する。実行している間は解析が止まる。
- 順番の保証はない。ほかのスクリプトに依存しないもの（アクセス解析など）向け。

## インラインスクリプトには効かない

- `src` のない `<script>`（インライン）に `defer` を付けても効果がない。`async` も付けてはいけない。
- 例外として、インラインの**モジュール**スクリプトには `async` を付けられる（`defer` は付けられない）。

## モジュールスクリプト

- `type="module"` は**既定で defer される**。`defer` 属性を付けても何も変わらない。
- `async` を付けると、モジュールとその依存を並行して取得し、揃ったらすぐ実行する。

## `async` と `defer` を両方書いたら

`async` が優先され、`async` だけを書いたのと同じになる。両方書くのは、`defer` にしか対応していない古いブラウザで `defer` として動かすため（仕様に書かれている目的）。

## my-note のエンジンでの使い方

数式のあるノートのページでは、次の順に `defer` で読み込んでいる。

```html
<script defer src="https://cdn.jsdelivr.net/npm/katex@0.19.1/dist/katex.min.js" ...></script>
<script defer src="katex-init.js"></script>
```

- `katex-init.js` が実行されるときには、`katex` が定義済みで、本文の `.math-inline` / `.math-display` もすべて DOM にある。
- `async` にすると、`katex-init.js` が先に実行されて `katex is not defined` になることがある。

CDN から読むスクリプトには [[subresource-integrity|SRI]] も付けている。

## 出典

- [`<script>`: The Script element（MDN）](https://developer.mozilla.org/en-US/docs/Web/HTML/Element/script)
- [HTML Standard — 4.12.1 The script element（WHATWG）](https://html.spec.whatwg.org/multipage/scripting.html#attr-script-defer)

#javascript #html #ブラウザ

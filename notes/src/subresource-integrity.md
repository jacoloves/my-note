---
created: 2026-12-12
updated: 2026-12-12
---

# SRI（Subresource Integrity）

`<script>` や `<link>` に、読み込むファイルの**ハッシュ**を書いておき、ブラウザに「ダウンロードした中身がそのハッシュと一致するか」を確かめさせる仕組み。[[cdn-basics|CDN]] から JS・CSS を読むとき、CDN 側で中身が書き換えられても、書き換えられたものは実行・適用されない。

```html
<script defer
  src="https://cdn.jsdelivr.net/npm/katex@0.19.1/dist/katex.min.js"
  integrity="sha384-a1WQdjRj162i159OYq041X6I4K8NenkrI09LlPmiHg0YOb7CR+wJOraXwK9abpnE"
  crossorigin="anonymous"></script>
```

## 動き

- ブラウザは、スクリプトを実行する前・スタイルシートを適用する前に、中身のハッシュを `integrity` の値と比べる。
- 一致しなければ読み込みを拒否し、**ネットワークエラー**として扱う（スクリプトは実行されず、CSS は適用されない）。

## `integrity` の書き方

- `<アルゴリズム>-<ハッシュの base64>` の形。使えるアルゴリズムは `sha256`・`sha384`・`sha512`。
- 空白区切りで複数書ける。ブラウザは**一番強いアルゴリズムのものだけ**を見て（SHA-256 < SHA-384 < SHA-512）、ほかは無視する。その中のどれか1つと一致すれば読み込む（別バージョンのファイルを両方許す、という使い方ができる）。

## `crossorigin="anonymous"` が要る理由

- 別オリジンのファイルに SRI を使うときは、CORS でリクエストしなければならない。サーバは `Access-Control-Allow-Origin` を返す必要がある（CDN は `*` を返すことが多い。jsDelivr も `*` を返すのを `curl -sI` で確認した）。
- `crossorigin` がないと `no-cors` モードのリクエストになる。`no-cors` だと、レスポンスの中身はページ側に渡されない。
- もし `no-cors` でも SRI が使えると、「推測したハッシュで読み込めたか・失敗したか」を見るだけで、他のサイトのリソースの中身を当てられてしまう（XS-Leak）。だからブラウザは `no-cors` のリクエストで SRI を使わせず、**`crossorigin` を付け忘れると必ず失敗する**。

## 使える要素

- `<script>`
- `<link>` のうち `rel` が `stylesheet`・`preload`・`modulepreload` のもの

画像や `fetch()` については、MDN のページには書かれていない。

## ハッシュの作り方

MDN にあるコマンド。出力の頭に `sha384-` を付ける。

```sh
cat FILENAME.js | openssl dgst -sha384 -binary | openssl base64 -A
```

CDN のファイルなら、ダウンロードしてそのまま計算できる（my-note のエンジンの step8 でやったこと）。

```sh
curl -sL https://cdn.jsdelivr.net/npm/katex@0.19.1/dist/katex.min.js \
  | openssl dgst -sha384 -binary | openssl base64 -A
# a1WQdjRj162i159OYq041X6I4K8NenkrI09LlPmiHg0YOb7CR+wJOraXwK9abpnE
```

- `-binary`: 16進数の文字列ではなく、生のバイト列でダイジェストを出す（base64 にするのはバイト列）。
- `-A`: base64 を1行で出す（途中で改行しない）。

URL にバージョンを固定しておかないと、CDN が新しいバージョンを返したときにハッシュが合わなくなり、読み込めなくなる。**SRI を付けるならバージョン固定とセット**。

## 守れないもの

- **後から読み込まれるファイル**。ES モジュールの入口が `import()` で追加のファイルを読む場合、`<script>` に書いた integrity が守るのは入口のファイルだけ（推測。MDN の SRI のページには、動的 import や import map の扱いは書かれていない）。my-note のエンジンでは、このため mermaid を ESM 版ではなく全部入りの `mermaid.min.js` にした。
- **CSS の中から参照されるフォント**など。`integrity` を書く場所がない。

## 関連する HTTP ヘッダー

`Integrity-Policy`（と `Integrity-Policy-Report-Only`）を返すと、`integrity` のない、または `no-cors` のスクリプト・スタイルの読み込みをブロックしたり、違反を報告させたりできる。

## 出典

- [Subresource Integrity（MDN）](https://developer.mozilla.org/en-US/docs/Web/Security/Subresource_Integrity)

#web #セキュリティ #cdn #ブラウザ

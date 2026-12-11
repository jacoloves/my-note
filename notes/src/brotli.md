---
created: 2026-12-12
updated: 2026-12-12
---

# Brotli

LZ77 とハフマン符号を組み合わせた**可逆圧縮のデータ形式**。Google の J. Alakuijala と Z. Szabadka が作り、2016年7月に RFC 7932 として公開された（Informational）。汎用の圧縮方式として最良クラスの効率を目指す、と RFC の概要に書かれている。

## 使われている場所

| 場所 | 内容 |
|---|---|
| [[woff2]] | フォントデータとメタデータの圧縮に Brotli を使う |
| HTTP 圧縮 | `Content-Encoding: br` として、HTML・CSS・JS などの転送時に使う |

## HTTP での扱い（`Content-Encoding: br`）

ブラウザは `Accept-Encoding` ヘッダで対応する圧縮方式を伝え、サーバが選んだ方式を `Content-Encoding` で返す。MDN の例では、ブラウザのナビゲーションの典型的なヘッダは `Accept-Encoding: gzip, deflate, br, zstd`。

- 対応開始バージョン（Wikipedia）: Firefox 44、Chrome 50、Opera 38、Edge 15、Safari 11。
- **主要ブラウザは `br` を HTTPS のときだけ `Accept-Encoding` に入れる。** Brotli の Google グループや Mozilla のバグ報告で確認できる。Chromium 系は localhost で送る例もあるという情報があるが、未確認。
- HTTPS だけにする理由として、中継する機器が内容を書き換えるのを防ぐため、という説明がある（Jim Roskind の blink-dev への投稿を引いた日本語記事）。**これは二次情報で、公式の説明とは確認できていない。**

## 仕様の構成

RFC 7932 の目次には、次の節がある。

- 7.3 Encoding of the Context Map（コンテキストマップの符号化）
- 8 Static Dictionary（静的辞書）

バイト指向の形式で、ハフマン符号以外のデータ要素は最下位ビットから詰める。

## 後続の拡張

RFC 9841「Shared Brotli Data Format」（2025年9月）は RFC 7932 を更新し、共有辞書・大きな LZ77 ウィンドウ・コンテナ形式（フレーミング）を追加した。

## 未確認のこと

- 静的辞書とコンテキストモデリングの中身（辞書の大きさ・内容、コンテキストの選び方）は、今回の検索では本文を確認していない。RFC 7932 の本文で確認する必要がある。
- gzip と比べた具体的な圧縮率・速度の数値。実際に圧縮して測る実験ノートにできそう。

## 出典

- [RFC 7932: Brotli Compressed Data Format](https://www.rfc-editor.org/info/rfc7932)
- [RFC 9841: Shared Brotli Data Format](https://www.rfc-editor.org/rfc/rfc9841.html)
- [Brotli（Wikipedia）](https://en.wikipedia.org/wiki/Brotli)
- [Content-Encoding（MDN）](https://developer.mozilla.org/pt-BR/docs/Web/HTTP/Reference/Headers/Content-Encoding)
- [Accept-Encoding header（MDN）](https://developer.mozilla.org/en-US/docs/Web/HTTP/Headers/Accept-encoding)
- [Intent to Ship: Brotli (Accept-encoding: br on HTTPS connection)（blink-dev）](https://groups.google.com/a/chromium.org/d/msg/blink-dev/JufzX024oy0/LWEC-FJ7AwAJ)
- [Brotli header is only sent on HTTPS connections（brotli グループ）](https://groups.google.com/g/brotli/c/fN6M9A8aRnM)
- [なぜHTTPS接続時しかBrotliエンコーディングを要求しないのか？（クラスメソッド）](https://dev.classmethod.jp/articles/why-browser-suppot-brotli-only-https-connection/)

#圧縮 #http #web

---
created: 2026-12-09
updated: 2026-12-09
---

# ブラウザの preconnect と1スレッドのサーバ

ブラウザは、まだリクエストを送る予定がない段階で、**サーバへの接続（DNS・TCP・TLS）だけを先に済ませておく**ことがある。これを preconnect と呼ぶ。次のリクエストで接続の時間を省けるので速くなる。

## 2種類の preconnect

| 種類 | 誰が決めるか | 内容 |
|---|---|---|
| `<link rel="preconnect" href="https://fonts.example">` | ページの作者（リソースヒント） | 別オリジンへの接続を先に張らせる。同じオリジンには効果がない（すでに接続があるため） |
| ブラウザ独自の先読み接続（speculative connection） | ブラウザ | Chrome は、プリロードの設定が既定か拡張のとき、新しいオリジンには既定で2本の接続を開く（下の dingxiong の記事。Chromium のソースを読んだ結果としての記述） |

問題になるのは後者。作者が何も書かなくても起きる。

## 1スレッドのサーバが固まる

接続を1つずつ順番に処理するサーバは、`accept` した接続から**リクエストが届くまで `read` で待つ**。ブラウザが先読みで開いた接続は、TCP のハンドシェイクだけをして何も送らないことがある。その接続を先に `accept` すると、本物のリクエストが来ている別の接続に進めず、サーバ全体が止まる。

```mermaid
sequenceDiagram
  participant B as ブラウザ
  participant S as 1スレッドのサーバ
  B->>S: 接続A（先読み。何も送らない）
  B->>S: 接続B: GET /style.css
  S->>S: 接続Aを accept して read で待つ…
  Note over S: 接続Bは待たされる
  Note over B: ページが読み込み中のまま
```

報告されている例:

- Python の `python3 -m http.server`（当時の `HTTPServer` は1接続ずつ処理する）が、Chrome 61 で数回のリクエストのあとに固まる（bpo-31639、2017年）。strace で見ると、Chromium は3本のソケットを開き、Python はリクエストの来ない1本の `read` で止まっていた。
- Flask の開発サーバで、tcpdump で見ると Chrome が2本の接続を開き、1本は何も送らなかった（dingxiong の記事）。
- Django の開発サーバでも同じ現象のチケットがある（2011年）。

## 対策

| 対策 | 効果 | 例 |
|---|---|---|
| 接続ごとにスレッドを立てる | 先読みの接続を待っている間も、ほかの接続を処理できる。根本的な対策 | Python 3.7 で `ThreadingHTTPServer` が追加され、`python -m http.server` もこれを使うようになった。Flask の `threaded=True` |
| 読み込みのタイムアウト | 何も送らない接続を一定時間で閉じる。1スレッドのままでよいが、その時間だけ待たされる | Rust の `TcpStream::set_read_timeout` |
| リバースプロキシを前に置く | Nginx はリクエストを受け取ってからアップストリームに接続するので、先読みの接続はプロキシで止まる | 記事の案 |
| ブラウザ側で先読みを止める | 自分のブラウザだけの対策 | Chrome のプリロード設定を変える |

Python のドキュメントは `ThreadingHTTPServer` について、「ソケットを先に開いておくブラウザに対応するのに便利。`HTTPServer` はそれを永遠に待ってしまう」と書いている。

## my-note のエンジンでの選択

my-note の serve サブコマンドは、ローカルで自分だけが見る用途なので、**1スレッド＋読み込みのタイムアウト 500ms** にした。127.0.0.1 なら本物のリクエストは数ミリ秒で届くので、短いタイムアウトでも困らない。待たされる時間が気になったら、接続ごとにスレッドを立てる形に変える。

タイムアウトの長さで待ち時間がどう変わるかを測った記録は [[browser-preconnect-experiment]]。

## 出典

- [rel="preconnect"（MDN）](https://developer.mozilla.org/en-US/docs/Web/HTML/Reference/Attributes/rel/preconnect)
- [Preconnect（Chromium design documents）](https://www.chromium.org/developers/design-documents/network-stack/preconnect/)
- [Chrome preconnect breaks singly threaded servers（dingxiong）](https://dingxiong.github.io/posts/chrome-preconnect-breaks-singly-threaded-servers)
- [bpo-31639: http.server and SimpleHTTPServer hang after a few requests](https://bugs.python.org/issue31639)
- [http.server — ThreadingHTTPServer（Python ドキュメント）](https://docs.python.org/3/library/http.server.html)
- [Django ticket #16099](https://code.djangoproject.com/ticket/16099)

#http #chrome #ブラウザ

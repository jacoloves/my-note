---
created: 2026-12-09
updated: 2026-12-09
---

# 何も送らない接続で1スレッドのサーバがどれだけ待たされるかの実験

## 目的

[[browser-preconnect|ブラウザの preconnect]] のような「接続だけ張って何も送らない」接続があるとき、1スレッドのサーバで次のリクエストがどれだけ待たされるかを、読み込みのタイムアウトの長さごとに測る。

## 環境と素材

- macOS、Rust 1.92（cargo 1.92.0）
- サーバ: my-note のレンダリングエンジンの `serve` サブコマンド（std の `TcpListener` だけで書いた、接続を1つずつ順番に処理するサーバ）。手順は `describe/step7-serve.md`
- 接続ごとに `TcpStream::set_read_timeout` を設定し、その長さを変えて測る

サーバの accept ループの要点:

```rust
loop {
    let (stream, _) = listener.accept()?;
    // 何も送ってこない接続で、ずっと待たないようにする
    stream.set_read_timeout(Some(READ_TIMEOUT))?;
    // リクエスト行とヘッダを空行まで読み、ファイルを返して接続を閉じる
    handle_connection(stream, root, build_lock)?;
}
```

## 手順

1. サーバを起動する。

   ```sh
   cargo run -- serve ../notes/src ../public 3917
   ```

2. 別のターミナルで、Python で「接続だけして何も送らない」ソケットを1本開き、その直後に curl でリクエストして時間を測る。

   ```sh
   python3 -c '
   import socket, subprocess, time
   s = socket.create_connection(("127.0.0.1", 3917))   # 何も送らない（先読みの接続の代わり）
   t = time.time()
   out = subprocess.run(["curl", "-s", "-o", "/dev/null", "-w", "%{http_code}",
                         "http://127.0.0.1:3917/"], capture_output=True, text=True).stdout
   print(out, "elapsed %.2fs" % (time.time() - t))
   '
   ```

3. `READ_TIMEOUT` を変えてビルドし直し、2. を繰り返す。

## 結果

| `READ_TIMEOUT` | curl の結果 | かかった時間 |
|---|---|---|
| 2秒 | 200 | 2.0 秒 |
| 500ms | 200 | 0.50 秒 |
| なし | （試していない） | 理屈では、何も送らない接続が閉じられるまで `read` で止まり、返ってこない |

サーバ側のログ（500ms のとき）:

```text
（リクエストが届かないまま 500ms たったので、接続を閉じました）
GET / HTTP/1.1 → 200
```

## 躓いた点と対処

- 最初はタイムアウトを「接続の処理を中断しました」という警告として出していた。macOS では、タイムアウトした `read` が `Resource temporarily unavailable (os error 35)` で返ってきた。これは EAGAIN で、Rust の `ErrorKind::WouldBlock` にあたる。
- Rust のドキュメントによると、タイムアウトのエラーの種類はプラットフォームで違う（Unix は普通 `WouldBlock`、Windows は `TimedOut` のことがある）。両方を「タイムアウト」として扱い、警告ではなく情報として1行出すようにした。

```rust
Err(err) if matches!(err.kind(), io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut) => {
    println!("（リクエストが届かないまま {}ms たったので、接続を閉じました）", READ_TIMEOUT.as_millis());
}
```

## 読み取れること

- 何も送らない接続が1本あるだけで、その後ろのリクエストは**ちょうどタイムアウトの長さだけ**待たされる。1スレッドのサーバでは、タイムアウトの長さがそのまま待ち時間の上限になる。
- 127.0.0.1 では本物のリクエストは数ミリ秒で届くので、500ms まで縮めても本物のリクエストは失われない。ただし待ち時間は 0 にはならない。0 にするには接続ごとにスレッドを立てる必要がある。

## 出典

- [TcpStream::set_read_timeout（Rust 標準ライブラリ）](https://doc.rust-lang.org/std/net/struct.TcpStream.html#method.set_read_timeout)

#rust #http

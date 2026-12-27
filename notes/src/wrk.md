---
created: 2026-12-27
updated: 2026-12-27
---

# wrk

HTTP サーバーに負荷をかけて性能を測る**ベンチマークツール**。マルチスレッドで、epoll や kqueue などのイベント通知を使うため、マルチコアのマシン1台でも高い負荷を出せる。LuaJIT スクリプトで、リクエスト生成・レスポンス処理・独自レポートを書ける。公式リポジトリは wg/wrk。

## 基本の使い方

```bash
wrk -t12 -c400 -d30s http://127.0.0.1:8080/index.html
```

30秒間、12スレッドで400本の HTTP 接続を維持して負荷をかける。

## オプション

| オプション | 意味 |
|---|---|
| `-c, --connections` | 維持する接続の総数。各スレッドが「接続数 ÷ スレッド数」本を担当する |
| `-d, --duration` | テスト時間（`2s`、`2m`、`2h` など） |
| `-t, --threads` | スレッド数 |
| `-s, --script` | LuaJIT スクリプト |
| `-H, --header` | 追加するヘッダ（例: `"User-Agent: wrk"`） |
| `--latency` | レイテンシの詳細統計を表示する |
| `--timeout` | この時間内にレスポンスが来なければタイムアウトとして記録する |

## 出力の例（README より）

```
Running 30s test @ http://127.0.0.1:8080/index.html
  12 threads and 400 connections
  Thread Stats   Avg      Stdev     Max   +/- Stdev
    Latency   635.91us    0.89ms  12.92ms   93.69%
    Req/Sec    56.20k     8.07k   62.00k    86.54%
  22464657 requests in 30.00s, 17.76GB read
Requests/sec: 748868.53
Transfer/sec:    606.33MB
```

## Lua スクリプト

スクリプトは setup・running・done の3フェーズで動く。各スレッドは独立した Lua 環境を持つ。

| 関数 | 役割 |
|---|---|
| `setup(thread)` | スレッド起動前に1回呼ばれる |
| `init(args)` | スレッド開始時に1回呼ばれる。引数は `--` の後ろに書く |
| `request()` | 送る HTTP リクエスト文字列を返す |
| `response(status, headers, body)` | レスポンスごとに呼ばれる |
| `delay()` | 次のリクエストまでの待ち時間をミリ秒で返す |
| `done(summary, latency, requests)` | 終了時に呼ばれる。`latency:percentile(99.0)` などで集計できる |

グローバルの `wrk` テーブルで method・path・headers・body を書き換えられる。`wrk.format(...)` でリクエスト文字列も組み立てられる。

## 注意点

- 負荷をかける側のマシンに、エフェメラルポートの余裕が必要。クローズしたソケットを素早く再利用できる設定も要る。
- 対象サーバーの `listen(2)` の backlog は、同時接続数より大きくする。接続開始時の集中を受け止めるため。
- method・path・headers・body を固定で変えるだけなら、性能への影響はない。リクエストを毎回組み立てる処理や `response()` の使用は、出せる負荷を下げる。`response()` が未定義なら、wrk はヘッダとボディの解析を省略する。

## 関連ツール

- **wrk2** — wrk の派生版。`-R` で指定した一定のスループットで負荷をかけ、高パーセンタイルのレイテンシをより正確に測ることを目的にしている。

## 未確認のこと

- 今回は README と SCRIPTING の記述を読んだだけで、実際には動かしていない。出力や挙動は手元で未検証。
- 検索結果の中に「`--latency` は wrk2 だけのオプション」という記述があったが、本家の README に `--latency` があるため誤りと判断した。

## 出典

- [wg/wrk（GitHub）](https://github.com/wg/wrk)
- [wrk README](https://raw.githubusercontent.com/wg/wrk/master/README.md)
- [wrk SCRIPTING](https://raw.githubusercontent.com/wg/wrk/master/SCRIPTING)
- [idio/wrk2](https://www.github.com/idio/wrk2)

#benchmark #http #lua

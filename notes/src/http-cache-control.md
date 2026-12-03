---
created: 2026-12-04
updated: 2026-12-04
---
# HTTP の Cache-Control

HTTP のレスポンスヘッダーで、キャッシュを「どこで・どのくらいの期間」使ってよいかをサーバーが指示する仕組み。[[cdn-basics|CDN]] のエッジのような共有キャッシュも、ブラウザのキャッシュも、このヘッダーに従う。

## 主なディレクティブ

| ヘッダー | 効果 |
|---|---|
| `max-age=N` | 生成から N 秒間は新鮮とみなす。`Age` ヘッダーの値が、この期間に数えられる。ブラウザにもエッジにも効く |
| `s-maxage=N` | **共有キャッシュ（CDN やプロキシ）だけ**の期限。ブラウザなどの private キャッシュは無視する |
| `stale-while-revalidate` | 期限切れでも古い応答を返しつつ、裏で再確認する。遅延を隠せる代わりに、少しの間は古い内容が出る |
| `public` | 共有キャッシュに保存してよい |
| `must-revalidate` | 期限切れ後は、必ずオリジンに再確認する |

## 評価の順序

共有キャッシュでは、次の順で期限が決まる（http.dev の解説による）。

1. `s-maxage`
2. `max-age`
3. `Expires`

`s-maxage` を使うと `proxy-revalidate` も暗黙に付く、という記述もある（http.dev）。

## 認証付きリクエスト

`Authorization` ヘッダー付きのリクエストへの応答は、`public`・`s-maxage`・`must-revalidate` のどれかがレスポンスにない限り、共有キャッシュに保存されない。

## 期限切れ後の再確認

`ETag` や `Last-Modified` を併用すると、期限切れ後に「中身が変わっていなければ再ダウンロードしない」条件付き取得ができる。通信量を抑えられる。

## TTL の長さのトレードオフ

| TTL | ヒット率 | 更新の反映 |
|---|---|---|
| 長い | 上がる | 遅れる |
| 短い | 下がる | 速い |

更新の少ない画像のようなファイルは長め、頻繁に変わるページは短めにするのが基本。

## 注意点

- MDN の Cache-Control と HTTP caching、http.dev の検索結果の抜粋からの整理。ページ本文は取得していない。`s-maxage` と `stale-while-revalidate` の細部は MDN と http.dev の要約が中心で、厳密な文言は RFC 9111 で確認する。
- `public` と `must-revalidate` の1行説明は、上記の `Authorization` の記述に出てくる名前を補った一般的な説明で、今回の検索では個別に裏取りしていない。

## 出典

- [Cache-Control header（MDN）](https://developer.mozilla.org/en-US/docs/Web/HTTP/Headers/Cache-control)
- [HTTP caching（MDN）](https://developer.mozilla.org/en-US/docs/Web/HTTP/Caching)
- [HTTP Caching（RFC 9111）](https://datatracker.ietf.org/doc/rfc9111/)
- [HTTP Caching（http.dev）](https://http.dev/caching)

#http #キャッシュ #cdn

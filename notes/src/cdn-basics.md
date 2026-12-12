---
created: 2026-12-04
updated: 2026-12-12
---
# CDN の基本

CDN（Content Delivery Network）は、世界中の拠点にコンテンツのコピーを一時保存し、利用者に近いサーバーから返す仕組み。元データを持つサーバーへのアクセスを減らし、応答を速くする。

## 登場するもの

```mermaid
flowchart LR
    U[利用者] -->|1. 名前解決| D[DNS]
    D -->|近いエッジを返す| U
    U -->|2. リクエスト| E[エッジサーバー<br/>世界中の拠点]
    E -.->|3. キャッシュになければ取得| O[オリジンサーバー<br/>元データの置き場]
```

| 役割 | 内容 |
|---|---|
| オリジンサーバー | 元のコンテンツを持つ、信頼できる情報源。更新はここで行う。自社運用のほか、AWS S3 などに置かれることもある |
| エッジサーバー | 世界中の拠点に置かれ、コンテンツのコピーを一時保存する |
| DNS | 利用者を近いエッジへ誘導する。リクエストに対して、近いエッジサーバーの名前を返す |

## ヒットとミス

| 状態 | 意味 |
|---|---|
| HIT | エッジだけで応答した。オリジンには触れていない |
| MISS | エッジがオリジンから取得し、コピーを保存した |
| BYPASS | キャッシュしないと判断した応答。MISS とは別の状態（Cloudflare の場合） |

- **ヒット率** = HIT ÷ 全リクエスト。Cloudflare の例では、39ヒット・2ミスで 39/41 ≒ 0.951。
- コピーをどのくらいの期間保持するかは、HTTP のヘッダーで決まる。詳細は [[http-cache-control]]。
- どのリクエストを「同じもの」とみなすかや、古いコピーを消す方法は [[cdn-cache-key-and-purge]]。
- CDN から読み込んだ JS・CSS が書き換えられていないかをブラウザに確かめさせる仕組みは [[subresource-integrity|SRI]]。

## 使われている例

- [[cloudinary]] は、変換した画像・動画を CDN にキャッシュして配信する。同じ変換への2回目以降のリクエストは、キャッシュから返る。

## 注意点

- 検索結果（Akamai の日本語解説、Zenn、Cloudflare の用語集）の抜粋からの整理で、各ページの本文は取得していない。
- BYPASS などの用語は Cloudflare の仕様。他の CDN では呼び方が違う可能性がある。

## 出典

- [CDN とは（Akamai）](https://www.akamai.com/jp/ja/cdn/what-is-a-cdn.jsp)
- [CDN の仕組みの解説（Zenn）](https://zenn.dev/cuolega/articles/27cd19eb2dd0bf)
- [Cache glossary（Cloudflare）](https://developers.cloudflare.com/cache/glossary/)
- [What is a cache hit ratio?（Cloudflare）](https://workers.cloudflare.com/learning/cdn/what-is-a-cache-hit-ratio)

#cdn #キャッシュ #web

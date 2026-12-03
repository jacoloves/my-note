---
created: 2026-12-04
updated: 2026-12-04
---
# CDN のキャッシュキーとパージ

[[cdn-basics|CDN]] のキャッシュには、「どのリクエストを同じものとみなすか」を決める**キャッシュキー**と、古いコピーを消す**パージ**がある。ヒット率と更新の反映速度は、この2つで大きく変わる。

## キャッシュキー

Cloudflare の既定のキーは、スキーム・ホスト・パス・クエリ文字列。設定次第で、Cookie・ヘッダー・デバイス種別もキーに加えられる。

- 同じキーのリクエストは、同じキャッシュを共有する。
- リクエストごとに変わる値がキーに入ると、キーが毎回変わり、同じものとして扱われない。ヒット率が上がらない主因の1つ。
  - 例: セッション ID、タイムスタンプ、`utm_*` などのマーケティングタグ
- [[cloudinary]] の変換は URL のパラメータで指定する。変換内容が違えば別のキー、同じ変換なら2回目以降は HIT になる。

## ヒット率が伸びない典型的な原因

- TTL が短すぎる（[[http-cache-control]]）
- URL にキャッシュを妨げるクエリ文字列が多い
- キャッシュ不可のヘッダーが付いている

## パージ

エッジのキャッシュは、TTL が切れるか、パージしない限り消えない。

| 方法（Cloudflare） | 単位 |
|---|---|
| URL 指定 | 特定の URL |
| プレフィックス | 特定のパス以下 |
| タグ | タグを付けたものをまとめて |
| ホスト名 | ホスト全体 |
| 全消去 | すべて |

パージ後は、**各データセンターの最初のリクエストが MISS** になり、その後は HIT に戻る。Cloudflare のブログには、パージを 150ms 未満で反映する取り組みの記事もある（本文は未確認）。

## 更新頻度と設計（整理）

```mermaid
flowchart TD
    A{更新頻度は?} -->|ほぼ変わらない| B[長い TTL<br/>変わるなら URL 自体を変える]
    A -->|ときどき変わる| C[中程度の TTL + パージで即時反映]
    A -->|頻繁に変わる| D[短い TTL か stale-while-revalidate]
```

この図は、上の事実から組み立てた整理で、出典に書かれた分類ではない（推測を含む）。

## 注意点

- Cloudflare のドキュメントの検索結果の抜粋からの整理。ページ本文は取得していない。
- キャッシュキーの既定値、BYPASS、パージの種類は Cloudflare の仕様。他の CDN では異なる可能性がある。

## 出典

- [Cache glossary（Cloudflare）](https://developers.cloudflare.com/cache/glossary/)
- [Investigating uncached responses（Cloudflare）](https://developers.cloudflare.com/cache/troubleshooting/investigating-uncached-responses/)
- [What is a cache hit ratio?（Cloudflare）](https://workers.cloudflare.com/learning/cdn/what-is-a-cache-hit-ratio)
- [Instant Purge（Cloudflare ブログ）](https://blog.cloudflare.com/instant-purge/)

#cdn #キャッシュ

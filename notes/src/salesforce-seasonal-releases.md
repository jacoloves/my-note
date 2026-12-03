---
created: 2026-12-03
updated: 2026-12-03
---
# Salesforce の季節リリース（Spring / Summer / Winter）

Salesforce の大型アップデートは、年2回でも四半期ごとでもなく、**年3回**。名前は Spring・Summer・Winter で、毎年この3つが同じ時期に繰り返される。

## 時期の目安

| リリース | 時期の目安 |
|---|---|
| Spring | 2月ごろ |
| Summer | 6月ごろ |
| Winter | 10月ごろ |

正確な日付は、Salesforce Trust の「Maintenances」タブに数か月前に公開される。ここに書いた月は目安。

## 名前の付き方

- リリース名には年が付く（Spring '26、Summer '26、Winter '27 など）。
- **Winter だけは次の年の名前になる。** 2026年10月ごろに出たのは Winter '27。年号が1つ先なので混同しやすい。
- 2026年の1年間では、Spring '26 → Summer '26 → Winter '27 の順に出ている。次は Spring '27（2027年2月ごろ）。

## 適用の流れ

```mermaid
flowchart LR
    A["Sandbox を先行アップグレード<br/>(本番の4〜6週間前)"] --> B["本番を順次アップグレード<br/>(3週連続の週末)"]
```

- Sandbox で先に新リリースを試せる期間が、本番の4〜6週間前にある。
- 本番は全インスタンスが一度に変わるのではなく、3週連続の週末に分けて順次適用される。自分の org がどの週末かは Trust サイトで確認する。
- 製品によっては、季節リリースとは別に月次で更新されるものもある。

## なぜ押さえておくか

廃止予定の機能や新機能は「Summer '27 で廃止」のようにリリース名で告知される。リリース名から時期を逆算できると、移行期限を読み違えない。

- 例: [[dataloader-cli-oauth]] の SOAP `login()` 廃止は Summer '27、つまり 2027年6月ごろが目安になる。

## 注意点

- 時期（2月・6月・10月）は検索結果の概要からの整理で、年ごとの正確な日付は未確認。
- Winter の年号が次の年になる点は、リリース名の実例（Winter '27 が2026年に出ていること）から読み取った。命名ルールそのものを説明した公式の記述は確認していない。

## 出典

- [Get to Know the Salesforce Release Process（Trailhead）](https://trailhead.salesforce.com/modules/sf_releases/units/sf_releases_start)
- [Salesforce Releases](https://www.salesforce.com/releases/)
- [Salesforce Quarterly Release Overview（PDF）](https://www.in.gov/iot/centralized-application-services/files/Salesforce-Quarterly-Release-Overview.pdf)

#salesforce #release

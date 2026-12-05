---
created: 2026-12-05
updated: 2026-12-05
---

# Blacksmith（GitHub Actionsの代替ランナー）

GitHub Actionsのランナーを提供する外部サービス。ワークフローはそのままに、主に`runs-on`の指定先を差し替えて使う。ジョブは使い捨てのFirecracker microVMで動く（ベンダー説明）。

## 個人アカウントでは使えない

公式クイックスタートに、**GitHub Organization限定で、個人アカウントのリポジトリでは使えない**と明記されている（2026-12-05確認）。

個人で試すなら、無料のOrganizationを作り、そこにリポジトリを置く（移す）ことになる。移管するとURLや所有者が変わるので、Secretsや外部連携の確認が必要になるはず（推測）。

## 導入方法

1. app.blacksmith.sh でGitHub Appをインストールする（使うリポジトリすべてに入れる）
2. Migration Wizard（書き換えPRを作ってくれる）か手作業で`runs-on`を変える

```yaml
jobs:
  test:
    # 変更前: runs-on: ubuntu-latest
    runs-on: blacksmith-2vcpu-ubuntu-2604
```

- `actions/cache`系はコード変更なしでBlacksmith側のキャッシュが使われる
- Dockerのレイヤキャッシュを使うなら`useblacksmith/setup-docker-builder`などに差し替える（追加料金）

## 料金（2026-12-05時点）

GitHub側の詳細は[[github-actions-billing|GitHub Actionsの課金の仕組み]]。

| 項目 | Blacksmith | GitHub-hosted |
|---|---|---|
| Linux x64 2vCPU（1分） | $0.004 | $0.006 |
| 無料枠 | 月3,000分（2vCPU x64換算、Organization単位） | privateはFreeで$12分（2vCPU Linuxで約2,000分。筆者換算） |
| publicリポジトリ | 公式の明記は未確認 | 標準ランナーは無料 |

- 大きいランナーは無料枠を比例して多く消費する（8vCPUなら実質750分。筆者換算）
- Sticky disk、Dockerレイヤキャッシュは各$0.50/GB/月
- GitHubが発表した「self-hostedランナーへの$0.002/分の課金」は延期中。再開されると外部ランナーの損得に影響しうる

## 効く場面・効かない場面

効きやすい:

- privateリポジトリで、無料枠を超えて課金が出ている
- ジョブが長い・並列が多く、PRの待ち時間が開発の詰まりになっている
- 依存解決、ツールのセットアップ、Dockerビルドなどキャッシュが支配的
- GitHubのlarger runnerを使っている（publicでも有料）

効きにくい:

- publicリポジトリ（標準ランナーが無料）
- 無料枠に収まり、待ち時間も気にならない
- 時間の大半が外部API待ちやデプロイ先の処理待ち（マシンが速くても縮まない。推測）
- 個人アカウントのまま使いたい

## 個人で細々やる場合

基本は不要。費用が出ていないなら削るものがなく、残る利点は速さだけ。

先にやれること:

- `actions/cache`や各`setup-*`のキャッシュを使う
- `concurrency`の`cancel-in-progress`で古い実行を止める
- `paths`フィルタで不要な実行を減らす
- 並列数や定期実行の頻度を見直す

それでも「待つのがつらい」「無料枠を超える」となったら検討する。外部サービスにコードを実行させることになるので、その信頼の判断も要る。

## 事例: Sansan（Bill One経費のFlutterアプリ）

https://buildersbox.corp-sansan.com/entry/2026/12/04/150000

8vCPU同士、各3回の平均。

| 項目 | GitHub larger runner | Blacksmith | 変化 |
|---|---|---|---|
| ワークフロー全体 | 328.3秒 | 201.3秒 | -38.7% |
| テストジョブ平均 | 263.1秒 | 132.8秒 | -49.5% |
| ツールのセットアップ | 22.4秒 | 1.7秒 | -92.6% |
| 依存解決 | 23.3秒 | 4.7秒 | -79.7% |

セットアップの短縮はSticky disk（追加料金）の効果とされている。

月額CI/CD費用は6月$3,054 → 10月$877 → 11月$1,718。ただし同時期に**テスト並列を20→6に削減し、アプリ配布の頻度と対象も絞っている**ので、削減額すべてがBlacksmithの効果ではない（記事内でも言及）。

## 考えたこと

- 事例の規模（月数千ドル、larger runner利用）だと効果が大きい。個人利用とは前提が違う。
- 費用削減は「ランナー変更」と「そもそも実行を減らす」を分けて考える。後者は無料でできる。

## 出典

- [BlacksmithによるCI/CD改善の事例（Sansan Tech Blog）](https://buildersbox.corp-sansan.com/entry/2026/12/04/150000)
- [Blacksmith Quickstart](https://docs.blacksmith.sh/introduction/quickstart)
- [Blacksmith Runners Overview](https://docs.blacksmith.sh/blacksmith-runners/overview)
- [Blacksmith Pricing](https://www.blacksmith.sh/pricing)
- [Blacksmith Security](https://www.blacksmith.sh/security)
- [GitHub Actions billing](https://docs.github.com/en/billing/concepts/product-billing/github-actions)
- [2026 pricing changes for GitHub Actions](https://github.com/resources/insights/2026-pricing-changes-for-github-actions)

#github-actions #ci #blacksmith

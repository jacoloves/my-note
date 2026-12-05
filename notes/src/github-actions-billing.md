---
created: 2026-12-05
updated: 2026-12-05
---

# GitHub Actionsの課金の仕組み

「ランナーの実行時間」と「ストレージ」の2つに課金される。請求先はワークフローを動かした人ではなく**リポジトリの所有者**。

## 無料になるもの

- publicリポジトリの標準GitHub-hostedランナー（**larger runnerはpublicでも有料**）
- self-hostedランナー
- GitHub PagesとDependabotでの標準ランナー利用

## privateリポジトリの無料枠（月次リセット）

| プラン | 実行時間の込み分 | artifact | cache（リポジトリごと） |
|---|---|---|---|
| Free（個人・Organization） | $12 | 500MB | 10GB |
| Pro | $18 | 1GB | 10GB |
| Team | $18 | 2GB | 10GB |
| Enterprise Cloud | $300 | 50GB | 10GB |

docsでは込み分は「分数ではなく金額」とされている。料金ページの「Freeは2,000分」表記は、Linux 2コア（$0.006）で換算した値と一致する。WindowsやmacOSを使うと、同じ金額で動かせる分数は減る。

## 1分あたりの単価

| ランナー | 単価 |
|---|---|
| Linux 1コア x64 | $0.002 |
| Linux 2コア x64 | $0.006 |
| Linux 2コア arm64 | $0.005 |
| Windows 2コア | $0.010 |
| macOS 3/4コア | $0.062 |
| Linux 4コア（larger） | $0.012 |
| Linux 8コア（larger） | $0.022 |

larger runnerはTeam / Enterprise CloudのOrganizationなどで使え、支払い方法の登録が必要。

## 計算のしかた

- **ジョブごとに分単位へ切り上げ**。10秒のジョブ6個は6分ぶんになる
- 失敗したジョブも実行時間ぶん課金される。再実行はその時間が追加される（5分で失敗し、再実行が10分なら計15分）

$$\text{実行料金} = \sum_{\text{job}} \lceil \text{実行分数} \rceil \times \text{単価}$$

例: Linux 2コアで4分10秒のジョブを月500回 → 5分 × 500 = 2,500分 × $0.006 = $15。Freeなら込み分$12を引いて$3（他の利用がない場合）。

## ストレージ

- artifactはGitHub Packagesと枠を共有し、cacheは別枠
- 時間単位で積算する（GB時間）。月末に消しても、それまでの分は請求に残る
- 超過単価: artifact/Packages $0.25/GB月、cache $0.07/GB月
- cacheは、上限を10GBより大きく設定した場合の超過分が課金対象
- ログとジョブサマリーは容量に数えない

## 上限に達したら

- 支払い方法が未登録なら、込み分を使い切った時点で利用が止まる
- 登録済みなら、予算（budget）で支出を制限できる。込み分の90%と100%でメール通知

## 2026年の価格改定

- 2026-01-01からGitHub-hostedランナーが最大39%値下げ
- 発表されたself-hostedランナーへの$0.002/分の課金（当初2026-03-01開始予定）は延期。新しい日付は出ていない

## 節約の方向

単価より先に、回数と時間を減らす。

- `concurrency`の`cancel-in-progress`、`paths`フィルタ
- キャッシュで依存解決を短縮
- 短いジョブを細かく分けすぎない（切り上げのぶん増える）
- artifactの`retention-days`を短くする

ランナー自体を替える選択肢は[[blacksmith|Blacksmith]]。

## 出典

- [GitHub Actions billing](https://docs.github.com/en/billing/concepts/product-billing/github-actions)
- [Actions runner pricing](https://docs.github.com/en/billing/reference/actions-runner-pricing)
- [GitHub Pricing](https://github.com/pricing)
- [2026 pricing changes for GitHub Actions](https://github.com/resources/insights/2026-pricing-changes-for-github-actions)

#github-actions #ci

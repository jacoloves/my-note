---
created: 2026-12-04
updated: 2026-12-05
---

# Anthropic Terraform Provider

Anthropicの組織設定やClaude Managed Agentsを、Terraformで宣言的に管理する公式プロバイダ。source は `anthropics/anthropic`。2026-12-03に0.1.0がパブリックベータとして出た。

- ベータ中はリソース型や引数が変わりうる。マイナーバージョンで破壊的変更が入ることもある。
- 公式のsourceは `anthropics/anthropic` だけ。別アドレスのプロバイダは認証情報を読める可能性がある、と公式が警告している。似た名前のコミュニティ製もある。
- Terraformの要件は、公式ドキュメントが1.11以上、READMEが1.0以上（write-only引数には1.11以上）と食い違う。1.11以上にしておけば両方を満たす。

```hcl
terraform {
  required_providers {
    anthropic = {
      source  = "anthropics/anthropic"
      version = "~> 0.1.0"
    }
  }
}

# organization_id を指定すると、認証情報がその組織のものかを plan のたびに検証する
provider "anthropic" {
  organization_id = var.organization_id
}
```

モジュール側でも `source` の指定が必要（ないと `hashicorp/anthropic` を探して失敗する）。

## 管理できるもの

| 分類 | 主なリソース |
|---|---|
| ワークスペース | `anthropic_workspace`, `anthropic_workspace_member` |
| 機械のID | `anthropic_service_account`, `anthropic_workspace_service_account` |
| キーレス認証(WIF) | `anthropic_federation_issuer`, `anthropic_federation_rule`, `anthropic_federation_rule_workspace` |
| 権限・統制 | `anthropic_rbac_group`, `anthropic_beta_spend_limit`, `anthropic_compliance_settings`, `anthropic_external_key`(CMEK) |
| 監視 | `anthropic_beta_telemetry_destination`（OpenTelemetry出力先） |
| Managed Agents | `anthropic_beta_agent`, `anthropic_beta_environment`, `anthropic_beta_vault`, `anthropic_beta_deployment`, `anthropic_skill` など |

データソースには `anthropic_workspaces`, `anthropic_organization_users`, `anthropic_workspace_rate_limits`, `anthropic_effective_spend_limits` などがある。

## 認証

必要な認証情報はリソースの分類で変わる。

| 認証情報 | ワークスペース・メンバー等 | サービスアカウント・フェデレーション | Managed Agents |
|---|---|---|---|
| Admin APIキー | ○ | × | × |
| ワークスペースのAPIキー | × | × | ○ |
| `org:admin` のトークン（ログイン / WIF） | ○ | ○ | 別スコープが必要 |

- 手元では `ant auth login --profile admin --scope org:admin`。Managed Agentsは通常のログインか、WIFなら `workspace:developer`。
- CIではWIF。[[github-actions-billing|GitHub Actions]]での apply は、環境変数ではなくプロファイルを使うことが推奨されている。
- キーやトークンを `provider` ブロックに書かない（planファイルに残る）。

## ガードレールに使えそうな機能

### ワークスペースの標準化

タグとデータレジデンシー（推論する地域の制限）をコードで指定できる。

```hcl
resource "anthropic_workspace" "research" {
  name = "research"
  tags = {
    env  = "prod"
    team = "platform"
  }
  data_residency = {
    allowed_inference_geos = ["us"]
    default_inference_geo  = "us"
  }
}
```

### 支出上限

```hcl
resource "anthropic_beta_spend_limit" "research" {
  amount = "50000" # 通貨の最小単位。USDなら $500.00
  scope  = { workspace = { workspace_id = anthropic_workspace.research.id } }
  period = "monthly" # daily / weekly / monthly（組織により使えないものがある）
}
```

- Consoleの組織で `organization` / `workspace` の上限をAPIから設定するのは**早期アクセス**。Anthropicのアカウントチームへの申請が必要。
- `user` 単位の上限はClaude Enterprise向け。
- `scope` や `period` を変えると削除してから作り直す。作成に失敗すると、次の apply が成功するまで上限がない状態になる。

### キーレス認証

GitHub Actionsの特定リポジトリ・ブランチだけに権限を渡す設定を、コードレビューの対象にできる。

```hcl
resource "anthropic_federation_rule" "deploy" {
  name      = "research-deploy"
  issuer_id = anthropic_federation_issuer.github.id
  match = {
    claims = {
      repository_id       = var.github_repository_id
      repository_owner_id = var.github_repository_owner_id
      ref                 = "refs/heads/main"
      event_name          = "push"
    }
  }
  oauth_scope = "workspace:developer"
  target = {
    service_account = { service_account_id = anthropic_service_account.ci.id }
  }
  workspace_id = anthropic_workspace.research.id
}
```

APIで作れるルールのスコープは `workspace:developer` か `workspace:inference` だけ。それ以外はConsoleで管理する。

## できないこと・制約

- APIキーの作成、招待、利用状況レポートは対象外。
- 組織の admin / billing メンバーは、ワークスペースへの追加・削除ができない。
- レート制限は、プロバイダ上はデータソース（読み取り）だけ。公式ドキュメントにはRate Limits APIで設定できる旨の記述がある。
- RBACグループのロール割り当ては読み取り専用（`role_ids`）。管理画面側で設定する。
- Bedrock / Claude Platform on AWS / Google Cloudでは、使えるリソースが限られる。たとえばAWS・Google Cloudではアクセス管理はIAM側。

## 運用の注意

### 削除

- `anthropic_workspace` の destroy はアーカイブ。**元に戻せず**、そのワークスペースのAPIキーもすべてアーカイブされる。
- `deletion_protection` は既定で `true`。消すには、先に `false` を apply してから destroy する。
- `anthropic_compliance_settings` の destroy はstateから外れるだけ。無効化するなら先に `state = "disabled"` を apply する。
- 外部キー(CMEK)の紐付けは一方向で、外せない。

### stateと秘密情報

- write-only引数（`token_wo` など）はstateにもplanにも残らない。値を変えるときは `_wo_version` を更新する。渡す変数は `ephemeral = true` にする。
- それ以外はstateに平文で残る。メンバーのメールアドレス、フェデレーション設定、システムプロンプトなども含む。暗号化とロックのあるリモートバックエンドが前提。

### 既存環境の取り込み

```hcl
import {
  to = anthropic_workspace.research
  id = "wrkspc_01AbCdEf23GhIj"
}
```

`terraform plan -generate-config-out=generated.tf` で雛形を生成できる。作成は多くがリトライされないので、失敗したら再 apply の前にオブジェクトができていないか確認する（重複しうる）。

支出上限は、同じ scope と period の上限が既にあると、apply でそれを取り込んで金額を上書きする。

## 考えたこと

ここは公式の記述ではなく、上の内容からの推測・方針案。

- これは「強制する仕組み」ではなく「**あるべき状態を宣言してレビューする仕組み**」と捉えるのがよさそう。実際に制限をかけるのはAnthropic側の設定。
- Consoleで直接変更する権限を持つ人は、Terraformを迂回できる。ガードレールにするなら、admin権限を絞る・定期的に `plan` してドリフトを検知する、が組になる。
- Terraform管理外で作られたリソースは `plan` の差分に出ない。データソースの一覧と突き合わせるなどの別の仕掛けが要る。
- `org:admin` を持つCIは強力なので、applyできるブランチと承認フローの保護が重要。
- 始めるなら、既存ワークスペースの import → 差分ゼロの確認 → WIF → 支出上限、の順が安全そう。

#terraform #anthropic #claude #iac #governance

## 出典

- [Terraform provider - Claude Platform Docs](https://platform.claude.com/docs/en/cli-sdks-libraries/sdks/terraform)（配下の authentication / behavior / operations ページ含む）
- [anthropics/terraform-provider-anthropic](https://github.com/anthropics/terraform-provider-anthropic)（README、CHANGELOG、docs/resources、docs/data-sources）
- [Workspaces - Claude Platform Docs](https://platform.claude.com/docs/en/manage-claude/workspaces)

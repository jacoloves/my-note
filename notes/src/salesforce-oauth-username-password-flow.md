---
created: 2026-12-03
updated: 2026-12-03
---
# Salesforce の OAuth Username-Password フロー

ユーザー名とパスワード（必要ならセキュリティトークン付き）をトークンエンドポイントに直接送って、アクセストークンを得る OAuth フロー。接続アプリ向けに廃止される予定で、移行先は Client Credentials か [[salesforce-jwt-bearer-flow|JWT Bearer]] など。SOAP API `login()` の廃止（[[dataloader-cli-oauth]]）とは別の話で、どちらも「パスワードを渡して認証する方式」を止める流れの一部。

## 仕組みと問題点

- クライアントがユーザーの資格情報を保存し、HTTP リクエストで送る。
- Salesforce は、資格情報をやり取りするため、次の条件がすべて揃うとき以外は避けるよう案内している: 信頼関係が高い、自社製のクライアント、データを Salesforce がホストしている、他の方式が使えない。
- MFA など、新しい認証の仕組みを迂回する。
- セキュリティトークンは、信頼されていないネットワークからのログインでパスワードの末尾に付ける自動生成のキー。パスワードとトークンの両方を保存することになる。

## 廃止の予定

| 項目 | 内容 | 確認の度合い |
|------|------|--------------|
| 廃止日 | 2027-02-20 | 公式記事 005461279 のタイトル「Retirement of the OAuth 2.0 Username-Password Flow by February 20, 2027」から。本文は読めていない |
| 当初の予定 | Winter '27 から延期された | 第三者の記事のみ。公式では未確認 |
| 対象 | 接続アプリ。外部クライアントアプリへの言及はない | 公式記事 005388592（2026-09-04 公開）を取得して確認 |
| 廃止後 | 該当する連携は動かなくなる | 同上 |
| エラー | `invalid_grant`（"authentication failure"） | 検索結果の要約のみ。公式記事の本文には記載なし |
| 新規組織 | Summer '26 以降に作成した組織では有効化できない、という記述が検索結果にある。古いヘルプには Summer '23 以降は既定でブロックとあり、食い違っている | 未確定 |

[[salesforce-external-client-app|外部クライアントアプリケーション]]はこのフローに対応していない。接続アプリから ECA に移るときは、アプリの種類とフローの両方を変える必要がある。

## 移行先

公式の KB 000886201（2026-08-18 公開）による使い分け。

| 状況 | 移行先 |
|------|--------|
| サーバー間連携で、ユーザーの文脈が不要 | Client Credentials フロー |
| 同じ組織で複数のユーザー名を使う | JWT Bearer フロー（[[salesforce-jwt-bearer-flow]]） |
| ユーザー本人が入力している | Web Server フロー（PKCE 付き）など |

### Client Credentials への移行手順（接続アプリの場合）

1. 接続アプリで「Enable Client Credentials Flow」にチェックを入れる（1回のみ。反映に数分かかる）。
2. 組織ごとに、App Manager の Manage > Edit Policies で、Client Credentials Flow の「Run As」にユーザーを指定する。従来のユーザー名を指定すれば、実行ユーザーを揃えられる。
3. クライアントコードを、Client Credentials のトークン取得に書き換える。

### 注意点

- Client Credentials は `login.salesforce.com` と `test.salesforce.com` に対応しない。組織の My Domain のログイン URL に切り替える。
- 発行されるアクセストークンは、両フローで少し違う。Client Credentials のほうが OAuth の標準に近い。
- Client Credentials は、外部クライアントアプリの Consumer Key と Consumer Secret を知っていれば誰でもトークンを取得できる、という性質がある（検索結果の公式ヘルプの要約）。

## 影響する連携の見つけ方

検索結果の要約によると、次のとおり。

- Login History では確実に拾えない。
- Connected Apps OAuth Usage にも、このフローの連携は出ない。
- 連携側の設定から、"Resource Owner Password Credentials" や "Password Grant" といった語を探す方法が提案されている。
- ベンダーが認証設定を管理している連携は、ベンダーの案内を確認する。

いずれも第三者の記述が中心で、公式では確認していない。

## 確認できていないこと

- 公式記事 005461279（廃止の告知そのもの）の本文。JavaScript 描画で読めなかった。経緯や対象組織の条件はここに書かれている可能性がある。
- リリースノート（`rn_security_oauth_unpw`）は取得していない。
- 廃止日の正確な扱い（2027-02-20 と Spring '27 の関係など）。
- Salesforce 製品の影響: Own from Salesforce の顧客側の対応は不要、と公式記事 005388592 にある。

## [[salesforce-auth-moc]] の中での位置づけ

廃止される側の認証方式。移行先の [[salesforce-jwt-bearer-flow]] と、接続先のアプリ [[salesforce-external-client-app]] の背景になる。SOAP の `login()` 廃止（[[dataloader-cli-oauth]]）と合わせて、パスワードを渡す認証が整理される流れの一部。

## 出典

- [Security Change: Retirement of the OAuth 2.0 Username-Password Flow by February 20, 2027（Salesforce ヘルプ）](https://help.salesforce.com/s/articleView?id=005461279&language=en_US) — タイトルのみ参照。本文は取得できず
- [Salesforce Platform: Migrate from OAuth Username-Password to Client Credentials Flow（Salesforce ヘルプ, 2026-08-18）](https://help.salesforce.com/s/articleView?id=000886201&language=en_US&type=1) — 本文を取得して確認
- [Salesforce Retirement of OAuth 2.0 Username-Password Flow and Impact on Own from Salesforce Products（Salesforce ヘルプ, 2026-09-04）](https://help.salesforce.com/s/articleView?id=005388592&language=en_US&type=1) — 本文を取得して確認
- [OAuth 2.0 Username-Password Flow for Special Scenarios（Salesforce ヘルプ）](https://help.salesforce.com/s/articleView?language=en_US&id=xcloud.remoteaccess_oauth_username_password_flow.htm&type=5) — 検索結果の要約のみ参照
- [Retirement of OAuth 2.0 Username-Password Flow for Connected Apps (Release Update)（Salesforce ヘルプ）](https://help.salesforce.com/s/articleView?language=en_US&id=release-notes.rn_security_oauth_unpw.htm&release=264&type=5) — 検索結果の要約のみ参照
- [Salesforce OAuth Username-Password Flow Retirement（Salesforce Time）](https://salesforcetime.com/2026/10/15/salesforce-oauth-username-password-flow-retirement/) — 第三者の記事。検索結果の一覧のみ参照

#salesforce #oauth #username-password-flow

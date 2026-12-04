---
created: 2026-12-03
updated: 2026-12-04
---
# Salesforce の OAuth 2.0 JWT Bearer フロー

証明書で署名した JWT を渡してアクセストークンを得る、サーバー間連携向けの OAuth フロー。ブラウザでのユーザー操作を挟まないので、夜間バッチのような無人実行に向く。[[salesforce-external-client-app|外部クライアントアプリケーション]]でも使える。

## 仕組み

```mermaid
sequenceDiagram
    participant S as 連携側サーバー
    participant SF as Salesforce (トークンエンドポイント)
    Note over S: 秘密鍵で JWT に署名
    S->>SF: POST grant_type=urn:ietf:params:oauth:grant-type:jwt-bearer<br/>assertion=署名済みJWT
    Note over SF: アプリに登録済みの証明書で署名を検証<br/>事前承認済みか確認
    SF-->>S: アクセストークン（リフレッシュトークンは発行されない）
```

- 署名は RSA SHA-256（楕円曲線を使う方式は [[ecdsa-p256|ECDSA P-256]]）。Salesforce 側には X.509 証明書（公開鍵）を登録し、秘密鍵は連携側が持つ。
- 証明書は 4 KB 未満にする必要がある。大きい場合は DER 形式のファイルを使うとよい。
- ユーザーの同意画面は出ない。そのかわり、アプリを事前に承認しておく必要がある。

## JWT のクレーム

| クレーム | 入れる値 |
|----------|----------|
| `iss` | アプリの client_id（Consumer Key）。アプリを保存したときに発行される |
| `sub` | 接続するユーザーのユーザー名 |
| `aud` | ログインのホスト（`login.salesforce.com` や `test.salesforce.com` など） |
| `exp` | 有効期限。3分のクロックずれが許容される |

トークンエンドポイントへ `grant_type=urn:ietf:params:oauth:grant-type:jwt-bearer` と、署名した JWT を `assertion` として POST する。

## 事前承認（pre-authorization）

サーバーから使う場合、アプリの Permitted Users ポリシーを「Admin approved users are pre-authorized」にするのが一般的。接続するユーザーには、アプリの許可リストに追加したカスタム権限セットを割り当てる。

## Client Credentials フローとの使い分け

- Salesforce の案内では、連携用のIDが1つで足りるなら Client Credentials フローを推奨している。
- 同じ組織内で複数のユーザー名として接続したいときは、JWT Bearer フローを使う。
- どちらも ECA に対応している。[[salesforce-oauth-username-password-flow|Username-Password フロー]]は ECA に対応しておらず、Client Credentials または JWT Bearer への移行が案内されている。

## SOAP login() 廃止との関係

Salesforce のヘルプ記事「SOAP API login() retirement in versions 31.0–64.0 (Summer '27)」（2026-10-12 公開）には、次の記述がある。

- API バージョン 31.0〜64.0 の SOAP API `login()` を Summer '27 のリリースで廃止する。
- 人間のユーザーが介在しない無人のサーバー間連携では、Client Credentials か JWT Bearer のどちらかを選ぶ。JWT は「client secret の代わりに署名済みの証明書を使う」。
- どちらもアクセストークンを返し、以降の API 呼び出しで SOAP の session ID の代わりになる。
- Summer '26 で、新しい挙動を先に試せる任意のユーザー権限「Use API Auth」が追加された。

これで、[[dataloader-cli-oauth]] の元記事にあった「Summer '27 で廃止予定」は、公式のヘルプ記事でも確認できた。

## DataLoader CLI は JWT に対応しているか

現時点では、対応済みとは確認できていない。

- Trailblazer Community の投稿（Data Loader 66.0.0 の質問）で、Salesforce 側の回答者が次の趣旨を書いている。CLI の OAuth Web Server フロー対応は対話用であり、ヘッドレス用途ではユーザー名・パスワードによる認証を設定する。JWT Bearer フローは「later this year」に、SOAP `login()` 廃止に伴うパスワード認証の置き換えとして対応予定。
- 投稿に年の表示がなく、「later this year」がいつかは判断できない。
- Data Loader のバッチモードの公式ガイドは取得できず、JWT への言及があるかは確認できていない。検索結果の要約では、ガイドにはパスワード暗号化の説明があるのみで、JWT の記述は見当たらなかった。
- Windows 専用という記述が、検索結果の要約にあった（CLI の話）。

実際に使うときは、使っているバージョンの Data Loader Guide とリリースノートで JWT 関連の設定項目があるかを確認する。

## 未確認のこと

- JWT Bearer フローの公式ヘルプの本文は、JavaScript で描画されるページで取得できなかった。クレームや証明書の条件は、検索結果に含まれる公式ヘルプの要約から書いている。
- `sf org login jwt` のオプションなど、Salesforce CLI 側の具体的なコマンドは、公式ページが 403 で読めず確認していない。

## [[salesforce-auth-moc]] の中での位置づけ

[[dataloader-cli-oauth]] で残った「無人バッチをどう認証するか」への候補。接続先のアプリは [[salesforce-external-client-app]] で用意する。

## 出典

- [OAuth 2.0 JWT Bearer Flow for Server-to-Server Integration（Salesforce ヘルプ）](https://help.salesforce.com/s/articleView?language=en_US&id=sf.remoteaccess_oauth_jwt_flow.htm&type=5) — 本文は取得できず、検索結果の要約のみ参照
- [Configure OAuth 2.0 JWT Bearer Flow for External Client Apps（Salesforce ヘルプ）](https://help.salesforce.com/s/articleView?language=en_US&id=xcloud.meta_configure_oauth_jwt_flow_external_client_apps.htm&type=5) — 同上
- [Salesforce Platform: Migrate from OAuth Username-Password to Client Credentials Flow（Salesforce ヘルプ）](https://help.salesforce.com/s/articleView?id=000886201&language=en_US&type=1) — 同上
- [SOAP API login() retirement in versions 31.0–64.0 (Summer '27)（Salesforce ヘルプ, 2026-10-12）](https://help.salesforce.com/s/articleView?id=005387171&language=en_US&type=1) — 本文を取得して確認
- [Data Loader via Command Line OAuth and Username Password issue（Trailblazer Community）](https://trailhead.salesforce.com/trailblazer-community/feed/0D5KX00000pNDHS0A4) — 本文を取得して確認

#salesforce #oauth #jwt

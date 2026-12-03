---
created: 2026-12-03
updated: 2026-12-03
---
# Salesforce の外部クライアントアプリケーション（External Client App）

外部システムが OAuth 2.0 などで Salesforce に接続するための枠組み。略して ECA。接続アプリケーション（Connected App）の後継として位置づけられていて、Trailhead には「External Client Apps pick up where Connected Apps left off. They are designed to be shared securely.」とある。

## 何が違うのか

接続アプリは作った時点で誰でも使える状態になり、使い方を制御しにくかった。ECA はこの点を直す方向で設計されている。

| 項目 | 接続アプリ | 外部クライアントアプリ（ECA） |
|------|-----------|------------------------------|
| 既定の利用範囲 | グローバルに利用可能 | 既定でローカル（作成した組織内）。安全側に倒してある |
| 設定の持ち方 | 1つの設定に全部が混在 | 開発者が見る Settings と、管理者が見る Policies に分離 |
| パッケージング | 1GP / 2GP の両対応（2GP は手作業が必要） | 2GP のみ |
| 配布状態 | （該当する設定なし） | Local / Packaged から選ぶ |
| Canvas、ユーザープロビジョニング、モバイルの PIN 保護、Apex ハンドラによる起動カスタマイズ | 使える | 使えない（Summer '25 時点の記述） |
| API Access Control（承認済みリストによる制限） | 使える | 不要。既定で閉じた（closed）設計 |
| サンドボックスのクローン | 常にコピーされる | パッケージ化されている場合のみコピーされる |

SAML / OpenID Connect、信頼される IP、セッションタイムアウト、Consumer Key/Secret の再生成、プロファイル・権限セットによるアクセス制限などは両方で使える。

## 開発者と管理者の役割分担

```mermaid
flowchart LR
    Dev[開発者] -->|Settings タブ| S["既定値の設定<br/>Consumer Key/Secret の保護"]
    Admin[管理者] -->|Policies タブ| P["組織ごとの利用ポリシー<br/>誰が使えるか・どう使うか"]
    S --> ECA[外部クライアントアプリ]
    P --> ECA
```

- **Settings**: 開発者が既定値や OAuth コンシューマーシークレットなど機密情報の保護を扱う。
- **Policies**: 管理者が自組織向けに調整する。パッケージ配布した先の組織の管理者が編集するポリシーはパッケージに含まれず、その組織にだけ効く。
- 1人が両方を担うことも多いが、権限は分けて付与できる。

[[dataloader-cli-oauth|DataLoader の OAuth 化]]で「コンシューマ鍵と秘密」を取得する場所は、この Settings 側にある。

## 配布状態（Distribution State）

- **Local**: 作成した組織の中だけで使う。
- **Packaged**: 第2世代（2GP）マネージドパッケージに入れて配布できる。

ローカルとパッケージ化の違いはこの設定だけ、と検索結果上の公式ヘルプの要約にある。OAuth 設定は、コンシューマー情報を持つグローバル設定ファイルと、その他を制御するローカル設定ファイルに分かれていて、機密情報がパッケージに入らないようになっている。

## 対応する OAuth フロー

Salesforce Ben の整理（Summer '25 時点）では次のとおり。

| 対応 | フロー |
|------|--------|
| ECA / 接続アプリの両方 | Web Server、User-Agent、Refresh Token、Token Exchange、JWT Bearer、Client Credentials、Device、Asset Token、Headless Identity |
| 接続アプリのみ | Username-Password（[[salesforce-oauth-username-password-flow]]）、SAML Bearer Assertion |

[[salesforce-jwt-bearer-flow|JWT Bearer]] と Client Credentials は ECA でも使える。ブラウザでの対話を挟まない無人実行向けのフローなので、[[dataloader-cli-oauth]] で挙がっていた「無人バッチをどう OAuth 化するか」の候補になりうる。ただし、DataLoader CLI がそれらを扱えるかは別問題で、このノートでは確認していない。

## 未確認のこと

- 接続アプリの新規作成制限や、サポート終了の時期。読んだ公式の Trailhead と Salesforce Ben の記事には記載がなく、公式ヘルプ（help.salesforce.com）は本文を取得できず読めなかった。
- 接続アプリから ECA への移行機能が存在する、という記述は Salesforce Ben にある。手順や条件は確認していない。
- 比較表の多くは第三者記事の整理で、Summer '25 時点の GA 機能に基づく。現行のリリースでは差が縮まっている可能性がある。

## [[salesforce-auth-moc]] の中での位置づけ

OAuth 接続の入れ物にあたる。[[dataloader-cli-oauth]] の GUI 側の設定はこの上に乗り、[[salesforce-jwt-bearer-flow]] のような無人実行向けのフローも、このアプリに設定する。

## 出典

- [Use External Client Apps When Connected Apps Won't Do（Trailhead）](https://trailhead.salesforce.com/content/learn/modules/external-client-app-basics/use-external-client-apps-when-connected-apps-wont-do)
- [External Client vs. Connected Apps: Comparing Salesforce's Next-Gen Integration Solutions（Salesforce Ben, Tom Bassett, 2025-08-11 / 更新 2026-05-01）](https://www.salesforceben.com/external-client-vs-connected-apps-comparing-salesforces-next-gen-integration/)
- [External Client Apps（Salesforce ヘルプ）](https://help.salesforce.com/s/articleView?language=en_US&id=xcloud.external_client_apps.htm&type=5) — 本文は取得できず、検索結果の要約のみ参照
- [Package an External Client App（Salesforce ヘルプ）](https://help.salesforce.com/s/articleView?id=sf.configure_packageable_external_client_apps.htm&language=en_US) — 同上

#salesforce #oauth #external-client-app

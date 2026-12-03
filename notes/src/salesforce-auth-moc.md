---
created: 2026-12-03
updated: 2026-12-03
---
# Salesforce 連携認証 MOC

Salesforce への外部連携の認証まわり（SOAP `login()` 廃止から OAuth への移行）を束ねるハブノート。[[moc|MOC]] の方針に従い、深掘りは配下のノートに任せる。

## きっかけ

- [[dataloader-cli-oauth]] — Summer '27 の SOAP `login()` 廃止で、DataLoader の無人バッチがどうなるかを検証した記事の整理。ここから全体が始まった。GUI は OAuth で通るが、CLI はブラウザでの認可が挟まる。

## 背景知識

- [[salesforce-seasonal-releases]] — Spring / Summer / Winter の年3回リリース。「Summer '27 で廃止」のようなリリース名から時期を読むための前提。

## 認証の部品

- [[salesforce-external-client-app]] — OAuth 接続の入れ物。接続アプリの後継で、開発者向けの Settings と管理者向けの Policies に分かれる。
- [[salesforce-jwt-bearer-flow]] — 証明書で署名した JWT でトークンを得るフロー。ブラウザ操作を挟まないので、無人バッチの本命候補。

## 廃止される方式

- [[salesforce-oauth-username-password-flow]] — パスワードを直接渡す OAuth フロー。接続アプリ向けに廃止予定で、移行先は Client Credentials や JWT Bearer。SOAP `login()` の廃止とは別の話。

## 関係

```mermaid
flowchart TD
    A["SOAP login() 廃止 (Summer '27)"] --> B[dataloader-cli-oauth]
    B -->|OAuth の入れ物| C[salesforce-external-client-app]
    B -->|無人実行の認証| D[salesforce-jwt-bearer-flow]
    C -->|JWT Bearer に対応| D
    E[salesforce-oauth-username-password-flow] -->|移行先| D
    E -.->|ECA は非対応| C
```

## 読む順番

1. [[dataloader-cli-oauth]] で、何が困るのかを掴む。
2. [[salesforce-external-client-app]] で、OAuth の入れ物を知る。
3. [[salesforce-jwt-bearer-flow]] で、無人実行の認証方法を知る。
4. [[salesforce-oauth-username-password-flow]] で、廃止される側の方式と移行先の使い分けを知る。

## まだノートになっていないこと

- Client Credentials フロー（JWT と並ぶ無人実行の選択肢）
- Salesforce CLI による認証（無人実行の代替手段）
- 接続アプリから外部クライアントアプリケーションへの移行

#moc #salesforce #oauth

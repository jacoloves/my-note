---
created: 2026-12-03
updated: 2026-12-03
---
# DataLoader CLI の OAuth 化（SOAP API login() 廃止対応）

Salesforce の Summer '27（[[salesforce-seasonal-releases|季節リリース]]の1つ）で SOAP API の `login()` が廃止される予定、という前提で、DataLoader の無人バッチ（CLI）がどうなるかを先行検証した記事の整理。記事は著者個人の検証記録で、公式手順ではない。

## 背景

- 従来の無人バッチは `config.properties` / `process-conf.xml` に「パスワード＋セキュリティトークン」または暗号化パスワード（`sfdc.password`）を置いて動かしていた。
- この方式はログイン履歴上 "SOAP Partner" として記録される。SOAP `login()` 廃止の影響を受ける可能性が高い、というのが著者の見立て（記事内でも推測扱い）。
- 先行テストとして「設定 > リリース更新」で SOAP API Login() のブロックを有効化すると、従来のバッチ処理は一切動かなくなった。

## 検証結果

| 対象 | 認証方式 | 結果 |
|------|----------|------|
| GUI（デスクトップアプリ） | OAuth（外部クライアントアプリケーション） | 通った |
| CLI（バッチモード） | OAuth（同上） | 認証は通ったが、ブラウザでの対話的な認可が挟まる |
| CLI（バッチモード） | 暗号化パスワード | ブロック有効化後は不可 |

### GUI を OAuth にする

1. 「設定 > アプリケーションマネジャ > 新規外部クライアントアプリケーション」で、OAuth を有効にした[[salesforce-external-client-app|外部クライアントアプリケーション]]を作る。
2. コールバックURLは DataLoader のバージョンで異なるので、使っているバージョンに合うものを確認する。
3. アプリケーションポリシーで自分のプロファイルを割り当てる。
4. DataLoader の設定画面に「コンシューマ鍵と秘密」のキーとシークレットを入力し、ログイン方法で OAuth を選ぶ。

### CLI を OAuth にする

`process-conf.xml` から `sfdc.password` を削除し、クライアントID/シークレットを設定すると OAuth フローになる。最初は失敗し、原因は2つあった。

- **落とし穴①**: GUI が OAuth ログイン時に書き出した `config.properties` の接続情報を、CLI が暗号キーで復号しようとして食い違った。認証に到達する前に失敗する。
- **落とし穴②**: クライアントシークレットを平文で書くと、DataLoader が暗号化済みとみなして復号しようとする。`encrypt.bat` で暗号化した文字列を書くと解消した。

どちらも、ログイン拒否ではなく次の復号エラーとして現れる。

```
Given final block not properly padded
```

解消後は CLI でも OAuth 認証が通り、Account のエクスポートに成功した。ただし実行時にブラウザが立ち上がり、認可操作が必要になる。

## 読み取れること

- CLI が内部で SOAP `login()` を強制しているわけではなく、CLI でも OAuth 自体は使える。
- ただし OAuth 2.0 Web Server フローは、CLI から呼んでもブラウザでの対話が前提になる。夜間バッチのような完全無人・定期実行とは相性が悪い。
- 著者が確認した範囲では、公式ドキュメント（DataLoader Guide, Summer '26 / v67 の「Run in Batch Mode」章）で無人・定期実行向けに案内されている認証は、暗号化した `sfdc.password` のみ。ガイドには「OAuth でログインするなら `sfdc.password` を削除する」という記載があり、CLI の OAuth Web Server フローは v64.0.1 以降で使える。
- 次の一手として著者が挙げているのは、[[salesforce-jwt-bearer-flow|JWT Bearer フロー]]（証明書ベースの無人認証）が DataLoader CLI で使えるかの検証と、Salesforce CLI など別の無人実行手段への移行の検討。JWT は記事では未検証。
- 記事の公開後に確認できた公式情報: SOAP `login()` の廃止は Salesforce のヘルプ記事でも告知されている。また Trailblazer Community の回答では、CLI の JWT Bearer 対応は「予定」とされている。詳細は [[salesforce-jwt-bearer-flow]] を参照。

## 注意点

- Summer '27 での廃止は「予定」。対象は API バージョン 31.0〜64.0 の `login()` で、Salesforce のヘルプ記事（2026-10-12 公開）に記載がある。影響範囲の詳細は公式のリリースノートで確認する。
- この整理は記事本文のテキストから作っている。記事中のスクリーンショット（約10枚）の内容は読めていない。

## [[salesforce-auth-moc]] の中での位置づけ

連携認証の話の入口。ここで出た問題（CLI の無人実行で OAuth が使えない）に、[[salesforce-external-client-app]] と [[salesforce-jwt-bearer-flow]] が答える形になっている。

## 出典

- [【Salesforce】Summer '27のSOAP API login()廃止で、DataLoaderの無人バッチ（CLI）はどうなる？──OAuth化を試してみた（Qiita, 2026-07-15, Hibiki Ishida）](https://qiita.com/hibiki-ishida/items/960914041ee64218ab08)

#salesforce #dataloader #oauth

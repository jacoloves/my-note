---
created: 2026-12-04
updated: 2026-12-04
---

# ChromeのP-256 CA鍵の信頼停止

Chromeは2027-03-15から、[[ecdsa-p256|ECDSA P-256]]を使う認証局（CA）の鍵を信頼しない予定。きっかけの投稿:

https://x.com/itnavi2022/status/2128764602725105722

投稿は「楕円曲線暗号はもう終わりか」という書き出しで、このChromeの方針を紹介している。

## Googleの発表内容（2026-12-03）

- 対象はP-256（secp256r1）を使う**CAの鍵**。
- 期限後、該当CAにチェーンするサイトにはChromeが全画面の警告を出す。
- 該当するサイトは、P-256鍵を使わないCA（できればCNSA 1.0準拠）の証明書に差し替える。
- サーバー自身の鍵も、P-256から移ることを強く推奨。鍵交換はハイブリッドの`X25519MLKEM768`を推奨。
- 理由は、緊急性の高まりを受けてPQC移行を加速するため。**P-256が破られたとは書かれていない。**
- 耐量子の認証はMerkle Tree Certificates（MTC）で行う方針。

## 自分のサイトを確認する

チェーン内のCA証明書の公開鍵を見る。次のコマンドはGoogleの発表ではなく二次情報の提案。

```sh
openssl s_client -connect example.com:443 -servername example.com -showcerts
# 出力されたCA証明書ごとに
openssl x509 -in ca.pem -noout -text   # prime256v1 / P-256 かを確認
```

ブラウザが組み立てるチェーンは、サーバーが送るものと異なる場合がある点に注意（推測を含む一般的な注意）。

## 考えたこと

- 「楕円曲線暗号の終わり」とまでは、発表からは言えない。発表が期限を切ったのはP-256のCA鍵の信頼で、他の曲線やRSAの扱いは明記されていない。
- 一方、長期的には楕円曲線暗号もRSAも量子計算機への耐性がないので、PQCへ移る流れ自体はある。
- サーバー鍵がRSAでも、中間CAがP-256なら影響を受けうる。自分の鍵の種類だけでなくチェーン全体を見る。
- 社内CAなどのプライベートCAが対象かは、発表に書かれていない。

#cryptography #security #tls #chrome

## 出典

- [Keeping HTTPS Connections Safe in Chrome（Google）](https://blog.google/security/keeping-https-connections-safe-in-chrome/)
- [Chrome P-256 distrust の解説（二次情報。確認コマンド）](https://thecybersecguru.com/news/chrome-p256-ca-distrust-march-2027/)

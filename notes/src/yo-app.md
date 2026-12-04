---
created: 2026-12-05
updated: 2026-12-05
---

# Yo（「Yo」だけを送るアプリ）

友だちの名前をタップすると「Yo」という一言が通知（テキストと音声）で届く、極端に単機能なメッセージアプリ。意味は文脈で受け手が読み取る。2014年に流行し、2026年に復活が告知された。

https://x.com/YoApp/status/2128820369611993586

公式アカウント [@YoApp](https://x.com/YoApp) の投稿（2026-12-04 UTC）。「Yo is back. 👋」とApp Storeへのリンクが載っている。

## 2014年の最初のYo

- 2014年4月1日に公開。作者はイスラエルの開発者 Or Arbel。Mobli の CEO だった Moshe Hogeg から「ボタン1つで人を呼べるアプリ」を頼まれ、8時間で作った。
- Appleには当初、単純すぎるとして却下された。
- 2014年6月に100万ドル、7月に150万ドルを調達（評価額500万〜1000万ドル）。累計の金額は報道により揺れがある。
- 2014年6月にハックされ、電話番号の取得やYoのなりすまし・大量送信が可能になった。修正後、ハックした本人が雇われた。
- 2019年までに300万ダウンロード超、送られたYoは1億超。
- 会社は2016年に閉鎖。アプリは「自動運転」状態で残り、2018年には維持費のためのPatreonが開設された。

## 通知の仕組みとしての使われ方

APIと IFTTT 連携があり、「何かが起きた」ことだけを知らせる通知チャンネルとして使えた。

- ワールドカップでゴールのたびにYo
- FedExの荷物が配達中になったらYo
- イスラエルのミサイル警報への応用

## 2026年の復活版

App Storeでの名称は「Yo - Just Yo App」。作者表記は「Yo by Or Arbel, operated by Christopher Eller」。公式サイトのコピーは「It's that simple. Again.」。

- 無料。電話番号・メールアドレス不要で、ユーザー名だけで使う
- Yoに加えて、写真・動画、グループ（友だち19人まで）に対応
- ウィジェット、Siri、CarPlay に対応
- Apple系はOS 26.0以降。Androidはベータ版（Google Play、F-Droid）
- 広告なし・トラッキングなしを掲げる
- Signal Protocolによるエンドツーエンド暗号化（公式の説明）
- 「YoIP」（Yo over IP）という仕様を公開し、オープンソース化（MIT。libsignalはAGPL-3.0）
- 鍵の透明性（key transparency）とプライベート連絡先検索は未実装と明記されている

確認した時点の公式サイトには、かつてのAPIや企業向け通知の説明は見当たらなかった。

## 考えたこと

- 情報量がほぼ「誰から・いつ」だけでも、事前の約束や状況があれば意味が通じる。Xのプロフィールの「Most efficient communication in the world」はそこを指していると思われる（推測）。
- 一言しか送れないアプリでも、復活版ではE2E暗号化を備えている。「誰が誰に・いつ」送ったかも守る対象、ということかもしれない（推測。公式サイトには sealed sender の記載がある）。

#yo #app #messaging #notification

## 出典

- [@YoApp の投稿](https://x.com/YoApp/status/2128820369611993586)（本文はfxtwitterのAPI経由で確認）
- [Yo (app) - Wikipedia](https://en.wikipedia.org/wiki/Yo_(app))
- [Yo - Just Yo App - App Store](https://apps.apple.com/app/id6834493649)
- [公式サイト justyo.co](http://justyo.co)

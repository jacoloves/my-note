---
created: 2026-12-04
updated: 2026-12-04
---
# Cloudinary

画像・動画の保管、加工、最適化、CDN 配信をまとめて行える SaaS。元ファイルを1つアップロードしておき、配信時に URL のパラメータで変換する。

## 仕組み

```mermaid
flowchart LR
    A[元ファイルを1つアップロード] --> B[Cloudinary に保存]
    B --> C["URL パラメータで変換<br/>(サイズ・形式・画質など)"]
    C --> D[初回リクエスト時に変換して CDN にキャッシュ]
    D --> E[2回目以降はキャッシュから配信]
```

- **URL 駆動の変換**: リサイズ、フォーマット変換、画質調整を URL で指定する。
- **非破壊**: 変換は派生版を作るだけで、元ファイルは変わらない。
- **CDN**: 変換結果は最初のリクエストで生成され、同じ変換への2回目以降のリクエストはキャッシュから返る。CDN は Free プランでも使える。仕組みは [[cdn-basics]]、キャッシュの扱いは [[cdn-cache-key-and-purge]] を参照。
- **動画**: 画像だけでなく、動画の管理・ストリーム配信・プレイヤーにも対応している。

## 主な機能

| 領域 | 内容 |
|---|---|
| 管理 | メディアライブラリで、ドラッグ&ドロップのアップロードやフォルダ整理ができる |
| 変換・最適化 | 画像・動画の URL 変換、動画のトランスコード |
| 配信 | 世界規模の CDN |
| 開発者向け | アップロードウィジェット、API、検索 |
| 向いている用途 | EC やメディアサイトなど大量のメディアを扱う場合。Headless CMS や Next.js との連携 |

## 料金

- Free プランがあり、クレジットカードなしで登録できる。
- 公式の開発者向け FAQ によると、ほぼ全機能が使え、本番利用もできる。条件は、30日間のクレジット使用量が上限内に収まること。
- 料金はクレジット制で、変換、ストレージ、帯域のどれにも使える。
- Free プランには配信面の制限が一部ある（例: ZIP などのアーカイブ形式は明示的な設定が必要）。有料プランにすると外れる。
- DAM 製品（Cloudinary Assets）の公式ドキュメントは Enterprise 向けの全機能を前提に書かれていて、Free プランで使えない機能もある。

## 注意点

- 検索結果の日本語記事には、2018〜2019年の古いものも混ざっている。
- クレジットの具体的な数値や現行の料金表は確認していない。
- 検索結果の要約までで、公式ドキュメントの本文は取得していない。内容は要約ベース。

## 出典

- [Cloudinaryが何を解決するのか（クラスメソッド）](https://dev.classmethod.jp/articles/solution-cloudinary/)
- [これから始める Cloudinary（クラスメソッド）](https://dev.classmethod.jp/articles/cloudinary-getting-started-no-code/)
- [Cloudinary Video 入門（クラスメソッド）](https://dev.classmethod.jp/articles/cloudinary-video-solution-overview/)
- [Cloudinary 開発者向け FAQ](https://cloudinary.com/documentation/developer_onboarding_faq.md)
- [Cloudinary 料金ページ](https://cloudinary.com/pricing)
- [Programmable Media service introduction](https://cloudinary.com/documentation/solution_overview)
- [Cloudinary Assets product overview](https://cloudinary.com/documentation/digital_asset_management_overview)

#cloudinary #saas #画像配信

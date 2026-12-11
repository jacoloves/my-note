---
created: 2026-12-12
updated: 2026-12-12
---

# WOFF2

**Webページでフォントを配信するための圧縮フォント形式**（WOFF File Format 2.0）。CSS の `@font-face` で読み込むフォントファイルを小さくまとめるために作られた。W3C勧告。

## 概要

| 項目 | 内容 |
|---|---|
| 目的 | `@font-face` で参照するフォントを効率よく配信すること |
| 圧縮方式 | [[brotli|Brotli]]。エントロピー符号化の改善と、フォントデータの前処理（冗長性の削減）で WOFF 1.0 より小さくなる |
| 対応範囲 | TrueType / OpenType の全体。可変フォント・カラーフォント・フォントコレクションを含む |
| 標準化 | 2018年3月に W3C 勧告。現行版は 2024年8月8日付 |
| ブラウザ対応 | 主要ブラウザがすべて対応 |
| 前身 | WOFF 1.0（圧縮に zlib を使う形式） |

- Brotli はGoogleがロイヤリティフリーのライセンスを確約している。リファレンス実装もGoogle。
- W3C の発表によると、Brotli はデコード時のCPU・メモリ負荷が重くならず、低スペックなモバイル端末でも使える。

## `@font-face` での書き方

古いクライアント向けに、WOFF2 を先、WOFF 1.0 を後ろに並べてフォールバックさせる。ブラウザは `src` の先頭から順に、読めるものを選ぶ。

```css
@font-face {
  font-family: "MyFont";
  src: url("myfont.woff2") format("woff2"),
       url("myfont.woff") format("woff");
}
```

## 未確認のこと

- WOFF 1.0 と比べた具体的な圧縮率（数値）は、今回調べた範囲では確認できていない。サイズ削減の程度は、実際にフォントを変換して測る必要がある（→ 実験ノートにできそう）。

## 出典

- [WOFF File Format 2.0（W3C, 2024-08-08）](https://www.w3.org/TR/2024/REC-WOFF2-20240808/)
- [WOFF 2.0, the inside scoop（W3C blog）](https://www.w3.org/blog/2018/woff-2-0-the-inside-scoop)
- [W3C press release: WOFF2 Recommendation](https://www.w3.org/press-releases/2018/woff2-rec)
- [Web Open Font Format（Wikipedia）](https://en.wikipedia.org/wiki/Web_Open_Font_Format)

#フォント #web #css

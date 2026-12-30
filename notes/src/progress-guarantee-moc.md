---
created: 2026-12-30
updated: 2026-12-30
---

# 進行保証 MOC

並行処理で「スレッドがいつか進めるか」を段階づけた**進行保証（progress guarantee）**を束ねるハブノート。[[moc|MOC]] の方針に従い、深掘りは配下のノートに任せる。

整理の軸は2つ。

- **ブロッキングか非ブロッキングか** — 一部のスレッドが止まっても進行が保証されるか。
- **最小限か最大限か** — 「誰か1つ」が進めばよいか、「すべて」が進むか。

## ブロッキング（ロックベース）

- [[blocking-synchronization]] — ロック保持者が止まると他が進めない方式。デッドロックフリーもここ。
- [[starvation-freedom]] — ロックを取ろうとする全スレッドがいずれ成功する、ロックベースの最大の保証。

## 非ブロッキング

- [[obstruction-freedom]] — 単独で動ければ完了する。最も弱い。競合が続くと誰も進めないことがある。
- [[lock-freedom]] — システム全体では必ず誰かが完了する。個々のスレッドは飢餓になりうる。
- [[wait-freedom]] — どのスレッドも有限ステップで完了する。最強。

## 関係

```mermaid
flowchart TD
    W[wait-free<br/>全スレッドが有限ステップで完了] --> L[lock-free<br/>誰かは必ず完了]
    L --> O[obstruction-free<br/>単独なら完了]
    S[starvation-free<br/>全スレッドがいずれ成功] --> D[deadlock-free<br/>誰かはいずれ成功]
```

矢印は「ならば」。ウェイトフリーならロックフリー、スターベーションフリーならデッドロックフリー。上段が最大の保証、下段が最小限の保証。前者の包含関係は、「wait-free > lock-free > obstruction-free > locking」という整理に基づく。

## 読む順番

1. [[blocking-synchronization]] で、ロックの何が問題なのかを知る。
2. [[starvation-freedom]] で、ロックベースの範囲での改善を知る。
3. [[obstruction-freedom]] → [[lock-freedom]] → [[wait-freedom]] の順に、非ブロッキングの強さを上げていく。

## 周辺

- [[memory-barrier]] — ロックフリーの実装で、メモリ操作の順序を制御するために使う。

## まだノートになっていないこと

- CAS（compare-and-swap）とABA問題
- ライブロック
- ソフトウェアトランザクショナルメモリ（STM）
- デッドロックフリー（今は[[blocking-synchronization]]の中で触れている）

#moc #並行処理

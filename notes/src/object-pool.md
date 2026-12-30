---
created: 2026-12-30
updated: 2026-12-30
---

# オブジェクトプール（object pool）

初期化済みのオブジェクトをあらかじめ用意（プール）しておき、必要なときに**借りて、使い終わったら返す**ことで再利用する生成系のデザインパターン。使うたびに生成・破棄する代わりに、確保と解放の回数を減らす。主な狙いは性能。

```mermaid
sequenceDiagram
    participant C as 利用側
    participant P as プール
    C->>P: 取得（acquire）
    P-->>C: 用意済みのオブジェクト
    C->>C: 使う
    C->>P: 返却（release）
    Note over P: 状態をリセットして次の利用へ
```

## 何が嬉しいか

- **生成コストを避ける** — 用意済みのオブジェクトがあれば、生成せずにすぐ返せる。
- **GCの負荷を減らす** — Unityのドキュメントは、生成と破棄の繰り返しがGC（ガベージコレクション）とCPUの負荷になるとして、プールで確保・解放の回数を抑えることを勧めている。Unityのチュートリアルでは、GameObjectの生成・破棄で起きるGCのスパイクが、ゲーム中のカクつきにつながると説明している。
- **メモリ断片化の抑制** — Game Programming Patternsが挙げる利点。空きメモリが小さく分断された状態を避けられる。
- 弾丸のように、頻繁に生成・破棄されるオブジェクトに向く。

## 注意点

- **ライフサイクル管理が複雑になる** — 借りる・返すは実際の生成・破棄ではないので、実装に注意が要る。
- **返却後の参照は無効になる** — 返したオブジェクトへ既存の参照を残していると、他の利用側が使っている最中のオブジェクトを触ることになる。
- **上限と枯渇** — 上限を設けた場合、上限に達した要求には、例外を投げるか、返却されるまでスレッドをブロックする、といった挙動になる。Unityの`ObjectPool<T>`は、プールがいっぱいのときに返却されたオブジェクトを破棄する。
- **再利用時に前の状態をリセットする** — これは検索した資料の直接の記述ではなく、実装上の一般的な注意（推測を含む）。
- **安い・短命なオブジェクトには効かない** — 近年のGCランタイムでは、プールのオーバーヘッドのほうが大きくなりうる。コンストラクタが高価なもの（DB接続、コンパイル済み正規表現）や、GCの停止が許されない場面（ゲームループ）で効果が出る、という主張が見つかった（1つのブログの見解）。

## 実装例

- **Unity** — `UnityEngine.Pool`の`ObjectPool<T>`が、再利用可能なオブジェクトプールの実装を提供している。Unity 2021 LTS以降で使える。
- **Go** — `sync.Pool`は、保持の保証がなく、GCが空いているエントリを回収できる。古典的なプールより予測しにくい。プロセッサごとのローカルプールをロックなしで使い、空のときだけmutex付きの共有プールに回る、という実装の説明もある。

## 関連

- 「無駄なコピーや確保を減らす」という方向性は、[[zero-copy|ゼロコピー]]と共通している。ただしゼロコピーはデータの移動を、オブジェクトプールはオブジェクトの確保を減らす。

## 出典

- [Object pool pattern - Wikipedia](https://www.Wikipedia.org/wiki/Object_pool)
- [Object Pool - Game Programming Patterns](https://www.gwern.net/docs/www/gameprogrammingpatterns.com/2544b2999a824032f521a531168b044d01722619.html)
- [Pooling and reusing objects - Unity Documentation](https://docs.unity.com/en-us/engine/current/manual/analysis/performance-memory/managed-memory/optimizing-code-managed-memory/reusable-code)
- [Use object pooling to boost performance of C# scripts in Unity](https://learn.unity.com/tutorial/use-object-pooling-to-boost-performance-of-c-scripts-in-unity)
- [Pattern: Object Pool](https://totoro-jam.github.io/battle-tested-patterns/patterns/object-pool/)
- [Object Pool - Java Design Patterns](https://www.java-design-patterns.com/patterns/object-pool)

#design-pattern #object-pool #gc #性能

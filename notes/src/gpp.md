---
created: 2026-12-06
updated: 2026-12-06
---

# g++（GNUのC++コンパイラ）

`g++`は、GCC（GNU Compiler Collection）でC++をコンパイルするときに使うコマンド。新しいコンパイラではなく、始まりは1987年。GCCの最初のベータ版が同年3月に公開され（当時の名前はGNU C Compiler）、C++対応はMichael Tiemannが書いた。

## `gcc`との違い

| コマンド | 主な用途 | C++標準ライブラリのリンク |
|---|---|---|
| `gcc` | C（`.cpp`などの拡張子ならC++としてコンパイル） | 自動ではしない |
| `g++` | C++ | 自動でする |

C++を`gcc`でビルドすると、リンク時に未定義シンボルのエラーになることがある。C++には`g++`を使う。

## macOSの`g++`はClang

手元のmacOSで`g++ --version`を実行した結果（2026-12-06）。

```text
Apple clang version 21.0.0 (clang-2100.1.1.101)
Target: arm64-apple-darwin25.5.0
```

`/usr/bin/g++`は、名前は`g++`でも中身はApple Clangで、GCCではない。ClangはLLVMプロジェクトのコンパイラで、GCCとは別の実装。

GCCを使う場合は`brew install gcc`で入れて、`g++-15`のようなバージョン付きの名前で呼ぶ（番号は入る版による）。

## 使い方

```cpp
// hello.cpp
#include <iostream>

int main() {
    std::cout << "hello\n";
}
```

```sh
g++ -std=c++20 -Wall -Wextra -o hello hello.cpp
./hello
```

| オプション | 意味 |
|---|---|
| `-std=c++20` | C++の規格の版を指定 |
| `-Wall -Wextra` | 主な警告を有効化 |
| `-O2` | 最適化 |
| `-g` | デバッグ情報を付ける |
| `-o 名前` | 出力ファイル名 |

C++20やC++23は言語の規格の版で、g++やClangはそれを実装するコンパイラ。

#cpp

## 出典

- [A Brief History of GCC](https://gcc.gnu.org/wiki/History)
- [Michael Tiemann - Wikipedia](https://en.wikipedia.org/wiki/Michael_Tiemann)
- [gcc-help: g++ versus gcc](https://gcc.gnu.org/pipermail/gcc-help/2002-December/031668.html)

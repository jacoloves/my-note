#!/bin/sh
# ============================================================
# pre-commit フックから呼ぶスクリプト
#   - ステージされたノート（notes/src/*.md）の frontmatter の updated を今日の日付にし、
#     書き換えた内容をステージし直す
#   - 中身の書き換えはエンジンの touch サブコマンドが行う（このスクリプトは対象を選ぶだけ）
#   - 壊れたノート（frontmatter が不正・タイトルがない等）があれば、コミットを止める
# ============================================================
set -eu # -e: コマンド失敗で即終了 / -u: 未定義変数参照でエラー

# git はフックをリポジトリ直下で実行するが、手で実行したときのために直下へ移動する。
cd "$(git rev-parse --show-toplevel)"

# 対象: ステージされた変更のうち、追加(A)・コピー(C)・変更(M)・名前の変更(R)された notes/src の .md。
# 削除(D)されたノートは書き換えようがないので除く。
# ノートのファイル名は kebab-case（空白を含まない）なので、改行区切りのまま単語分割して使う。
files=$(git diff --cached --name-only --diff-filter=ACMR -- 'notes/src/*.md')
if [ -z "$files" ]; then
  exit 0
fi

# cargo がない環境（エンジンをビルドできない）では、コミットを止めずに警告だけ出す。
if ! command -v cargo >/dev/null 2>&1; then
  echo "警告: cargo が見つからないため、ノートの updated を書き換えませんでした" >&2
  echo "  対処: frontmatter の updated を手で今日の日付にしてください。" >&2
  exit 0
fi

# ステージしていない変更も持つノートがあれば止める。
# 書き換えた後に git add すると、ステージしていなかった変更までコミットに入ってしまうため。
# shellcheck disable=SC2086 # files は意図して単語分割する
partial=$(git diff --name-only -- $files)
if [ -n "$partial" ]; then
  echo "エラー: ステージしていない変更があるノートの updated は書き換えられません:" >&2
  echo "$partial" | sed 's/^/  /' >&2
  echo "  原因: 書き換えた後のステージで、ステージしていない変更までコミットに入ってしまいます。" >&2
  echo "  対処: そのノートの変更をすべて git add するか、git stash で退避してからコミットしてください。" >&2
  exit 1
fi

# date +%F はローカルの時刻での YYYY-MM-DD（日本時間の 0〜9 時でも当日になる）。
# shellcheck disable=SC2086
cargo run --quiet --manifest-path engine/Cargo.toml -- touch "$(date +%F)" $files

# 書き換えた内容をステージし直す（書き換えなかったファイルを add しても何も変わらない）。
# shellcheck disable=SC2086
git add -- $files

#!/bin/sh
# ============================================================
# my-note リポジトリの初期セットアップスクリプト
#   - 会社マシンでも個人アカウント名義でコミットするため、
#     このリポジトリ限定（--local）で git のユーザー情報を設定する
#   - 何度実行しても同じ結果になる（冪等）
# ============================================================
set -eu   # -e: コマンド失敗で即終了 / -u: 未定義変数参照でエラー

# スクリプトの置き場所（＝リポジトリ直下）へ移動する。
# どのディレクトリから実行しても、このリポジトリの .git/config に書き込むため。
cd "$(dirname "$0")"

# git リポジトリ内でなければ、原因と対処を表示して終了する
if ! git rev-parse --is-inside-work-tree >/dev/null 2>&1; then
  echo "エラー: $(pwd) は git リポジトリではありません。" >&2
  echo "原因: clone 前、または .git が削除された可能性があります。" >&2
  echo "対処: git clone した my-note の直下で ./setting.sh を実行してください。" >&2
  exit 1
fi

# --local: このリポジトリの .git/config にだけ書き込む（会社用のグローバル設定は変更しない）
git config --local user.name shooonng
git config --local user.email 5511068t@gmail.com

# 設定できたかを表示して確認する
echo "✅ git user (local): $(git config --local user.name) <$(git config --local user.email)>"

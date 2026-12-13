#!/bin/sh
# ============================================================
# my-note リポジトリの初期セットアップスクリプト
#   - 会社マシンでも個人アカウント名義でコミットするため、
#     このリポジトリ限定（--local）で git のユーザー情報を設定する
#   - ノートの updated を書き換える pre-commit フックを登録する
#   - 何度実行しても同じ結果になる（冪等）
# ============================================================
set -eu # -e: コマンド失敗で即終了 / -u: 未定義変数参照でエラー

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

# ------------------------------------------------------------
# pre-commit フックに、ノートの updated を書き換えるスクリプトを登録する
#   - .git/hooks/ はリポジトリに含まれない（clone しても入らない）ので、ここで入れる
#   - 既存の pre-commit（git-secrets など）は残し、2行目に呼び出しを1行差し込む
#     （末尾に足すと、既存の最後のコマンドの失敗がスクリプトの終了コードにならず、無視されてしまう）
# ------------------------------------------------------------
hook=$(git rev-parse --git-path hooks/pre-commit)
# 差し込む行。`|| exit 1` で、ノートが壊れていたらコミットを止める。
call='"$(git rev-parse --show-toplevel)/engine/hooks/touch-updated.sh" || exit 1'

if [ ! -f "$hook" ]; then
  # フックがまだない: 新しく作る
  printf '#!/bin/sh\n%s\n' "$call" >"$hook"
elif ! grep -qF 'engine/hooks/touch-updated.sh' "$hook"; then
  # フックはあるが未登録: 1行目（#!...）の直後に差し込む
  tmp="$hook.tmp"
  {
    head -n 1 "$hook"
    echo "$call"
    tail -n +2 "$hook"
  } >"$tmp"
  mv "$tmp" "$hook"
fi
# mv で作り直したファイルは実行権限がないので、毎回付け直す
chmod +x "$hook"
echo "✅ pre-commit: $hook から engine/hooks/touch-updated.sh を呼びます"

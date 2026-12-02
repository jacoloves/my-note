# my-note

エバーグリーンノート型の個人ナレッジベース。`notes/src/*.md` にノートを書き貯め、
自作の Rust 製レンダリングエンジン（`engine/`、開発予定）で HTML 化して閲覧する。

## セットアップ

    git clone git@github.com:jacoloves/my-note.git
    cd my-note
    ./setting.sh   # このリポジトリ限定で git user を設定する

## 使い方

- ノートの書き方・ルールは [AGENTS.md](AGENTS.md) を参照する。
- エンジンができるまでは、Markdown を書いてコミットするだけでよい（GitHub 上でもそのまま読める）。

## Claude Code のモデル

`.claude/settings.json` で `opusplan` を指定しているため、Plan Mode では Opus、実装時は Sonnet が使われる。

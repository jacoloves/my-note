//! ファイルの変更を、更新時刻（mtime）のポーリングで検知する。
//!
//! 一定の間隔で、監視するディレクトリ直下のファイルの「パス → 更新時刻」の一覧（スナップショット）を取り、
//! 前回と1か所でも違えば「変わった」とみなす。
//!
//! - ファイルの追加・削除 → 一覧のキーが変わる
//! - ファイルの上書き保存 → 更新時刻が変わる
//!
//! OS のファイル監視 API（macOS の FSEvents など）は使わない。依存を増やさず、std だけで済ませるため。
//! ノートは数十件なので、0.5 秒ごとに一覧を取り直しても負荷は無視できる。

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, SystemTime};

/// ある時点の「ファイルのパス → 更新時刻」の一覧。
///
/// BTreeMap なので、2つのスナップショットを `==` で比べるだけで、追加・削除・更新のどれも検知できる。
pub type Snapshot = BTreeMap<PathBuf, SystemTime>;

/// `dirs` の各ディレクトリ直下のファイルについて、スナップショットを取る。
///
/// - サブディレクトリの中は見ない（notes/src・templates・static はどれも平ら）
/// - `.` で始まるファイルは見ない（`.DS_Store` や、エディタの一時ファイル `.foo.md.swp` など）
/// - 読めないディレクトリ・ファイルは飛ばす（存在しないノートのディレクトリは、ビルドの側でエラーになる）
pub fn snapshot(dirs: &[PathBuf]) -> Snapshot {
    let mut files = Snapshot::new();
    for dir in dirs {
        let Ok(entries) = fs::read_dir(dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if is_hidden(&path) {
                continue;
            }
            let Ok(metadata) = entry.metadata() else {
                continue;
            };
            if let (true, Ok(modified)) = (metadata.is_file(), metadata.modified()) {
                files.insert(path, modified);
            }
        }
    }
    files
}

/// ファイル名が `.` で始まるか。
fn is_hidden(path: &Path) -> bool {
    path.file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| name.starts_with('.'))
}

/// `interval` ごとにスナップショットを取り直し、変わっていたら `on_change` を呼ぶ（戻らない）。
///
/// 比べる相手は「`on_change` を呼ぶ前」に取ったスナップショット。
/// `on_change`（ビルド）の最中に保存されたファイルは、次の回に「変わった」と検知されて、もう一度ビルドされる。
pub fn watch(dirs: &[PathBuf], interval: Duration, mut on_change: impl FnMut()) -> ! {
    let mut last = snapshot(dirs);
    loop {
        thread::sleep(interval);
        let now = snapshot(dirs);
        if now != last {
            on_change();
            last = now;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::{self, File};

    /// テストごとの空のディレクトリ。
    fn empty_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("my-note-watch-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// 直下のファイルが、パスと更新時刻で入る
    #[test]
    fn snapshot_lists_files_with_mtime() {
        let dir = empty_dir("lists");
        fs::write(dir.join("a.md"), "a").unwrap();

        let snap = snapshot(std::slice::from_ref(&dir));

        let expected = fs::metadata(dir.join("a.md")).unwrap().modified().unwrap();
        assert_eq!(snap, Snapshot::from([(dir.join("a.md"), expected)]));
    }

    /// 複数のディレクトリをまとめて見る
    #[test]
    fn snapshot_covers_multiple_dirs() {
        let notes = empty_dir("multi-notes");
        let templates = empty_dir("multi-templates");
        fs::write(notes.join("a.md"), "a").unwrap();
        fs::write(templates.join("base.html.jinja"), "b").unwrap();

        let snap = snapshot(&[notes.clone(), templates.clone()]);

        let keys: Vec<&PathBuf> = snap.keys().collect();
        assert_eq!(
            keys,
            [&notes.join("a.md"), &templates.join("base.html.jinja")]
        );
    }

    /// 隠しファイルとサブディレクトリは入らない
    #[test]
    fn snapshot_skips_hidden_files_and_subdirs() {
        let dir = empty_dir("skips");
        fs::write(dir.join(".a.md.swp"), "x").unwrap();
        fs::create_dir(dir.join("sub")).unwrap();
        fs::write(dir.join("sub/b.md"), "b").unwrap();

        assert!(snapshot(&[dir]).is_empty());
    }

    /// 存在しないディレクトリは空として扱う（panic しない）
    #[test]
    fn snapshot_of_missing_dir_is_empty() {
        let dir = std::env::temp_dir().join("my-note-watch-does-not-exist");

        assert!(snapshot(&[dir]).is_empty());
    }

    /// 追加・更新・削除のどれでも、前のスナップショットと違うものになる
    #[test]
    fn snapshot_changes_on_add_modify_remove() {
        let dir = empty_dir("changes");
        let dirs = [dir.clone()];
        fs::write(dir.join("a.md"), "a").unwrap();
        let before = snapshot(&dirs);

        // 追加
        fs::write(dir.join("b.md"), "b").unwrap();
        let added = snapshot(&dirs);
        assert_ne!(added, before);

        // 更新: 内容の書き換えは同じ時刻に収まることがあるので、更新時刻を明示的に1秒進める
        let file = File::options().write(true).open(dir.join("a.md")).unwrap();
        let later = added[&dir.join("a.md")] + Duration::from_secs(1);
        file.set_modified(later).unwrap();
        let modified = snapshot(&dirs);
        assert_ne!(modified, added);

        // 削除
        fs::remove_file(dir.join("b.md")).unwrap();
        let removed = snapshot(&dirs);
        assert_ne!(removed, modified);
    }

    /// 何も変えなければ、同じスナップショットになる
    #[test]
    fn snapshot_is_stable_without_changes() {
        let dir = empty_dir("stable");
        fs::write(dir.join("a.md"), "a").unwrap();
        let dirs = [dir];

        assert_eq!(snapshot(&dirs), snapshot(&dirs));
    }
}

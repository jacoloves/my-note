//! my-note のレンダリングエンジン（ライブラリ部分）。
//!
//! main.rs（CLI）はこのライブラリを呼ぶだけの薄い層にし、
//! ロジックはすべてここに置いてテストしやすくする。

pub mod autolink;
pub mod error;
pub mod markdown;
pub mod math;
pub mod mermaid;
pub mod note;
pub mod render;
pub mod server;
pub mod site;
pub mod tag;
pub mod touch;
pub mod watch;
pub mod wikilink;
pub mod xpost;

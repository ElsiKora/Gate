//! The `repository` plugin: what the tracked tree holds, whatever the language. No secret is
//! tracked (`repository/tracked-secrets`), no large file is, unless the project needs it
//! (`repository/large-files`), and a word stands only in its own folder, once the project says
//! which (`repository/folder-words`). The rules run once per repository and see every tracked path.
//!
//! Built for `wasm32-wasip2` it is the component `repository.wasm`; natively it is a library the
//! tests call through [`PLUGIN`].

mod folder_words;
mod large_files;
mod paths;
mod tracked_secrets;
mod words;

pub use self::folder_words::{FolderWords, Options as FolderWordsOptions};
pub use self::large_files::{Extra, LargeFiles, Options as LargeFilesOptions};
pub use self::tracked_secrets::{Options as TrackedSecretsOptions, TrackedSecrets};

/// `repository/recommended`: the rules that need no option at `error`, a large file at `warning`.
/// `folder-words` says nothing without the project's own folders, so no preset turns it on.
const RECOMMENDED: &str = r#"{
    "tracked-secrets": { "level": "error" },
    "large-files": { "level": "error", "levels": { "large": "warning" } }
}"#;

/// `repository/adoption`: the same rules at `warning`, for a repository on its way to `recommended`.
const ADOPTION: &str = r#"{
    "tracked-secrets": { "level": "warning" },
    "large-files": { "level": "warning" }
}"#;

gate_sdk::plugin! {
    name: "repository",
    version: env!("CARGO_PKG_VERSION"),
    options: gate_sdk::NoOptions,
    rules: [TrackedSecrets, LargeFiles, FolderWords],
    generators: [],
    presets: [
        gate_sdk::Preset {
            name: "recommended",
            rules: RECOMMENDED,
        },
        gate_sdk::Preset {
            name: "adoption",
            rules: ADOPTION,
        },
    ],
}

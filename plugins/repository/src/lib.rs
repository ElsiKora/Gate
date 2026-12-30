//! The `repository` plugin: what the tracked tree holds, whatever the language. No secret is
//! tracked (`repository/tracked-secrets`), no large file is, unless the project needs it
//! (`repository/large-files`). Once the project says which folders, a word stands only in its own
//! folder (`repository/folder-words`) and folders side by side hold the same set
//! (`repository/sibling-folders`). The rules run once per repository and see every tracked path.
//!
//! Built for `wasm32-wasip2` it is the component `repository.wasm`; natively it is a library the
//! tests call through [`PLUGIN`].

mod compare;
mod css;
mod folder_words;
mod found;
mod large_files;
mod paths;
mod sibling_folders;
mod tracked_secrets;
mod words;

pub use self::folder_words::{FolderWords, Options as FolderWordsOptions};
pub use self::large_files::{Extra, LargeFiles, Options as LargeFilesOptions};
pub use self::sibling_folders::{Options as SiblingFoldersOptions, Set, SiblingFolders};
pub use self::tracked_secrets::{Options as TrackedSecretsOptions, TrackedSecrets};

/// `repository/recommended`: the rules that need no option at `error`, a large file at `warning`.
/// `folder-words` and `sibling-folders` say nothing without the project's own folders, so no preset
/// turns them on.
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
    rules: [TrackedSecrets, LargeFiles, FolderWords, SiblingFolders],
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

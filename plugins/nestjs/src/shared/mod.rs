//! Helpers the rules and generators share: opening the project's TypeScript sources, the source
//! walks, module loads, syntax queries, option patterns, finding locations and Prettier's printer.

pub mod decisions;
pub mod decorators;
pub mod globals;
pub mod js;
pub mod json_lines;
pub mod modules;
pub mod paths;
pub mod pattern;
pub(crate) mod prettier;
pub mod project;
pub mod report;
pub mod roots;
pub mod syntax;
pub mod tree;

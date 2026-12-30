//! A synthetic product plugin with one rule, `sample/no-tabs`. The tests of `gate-release-plugin`
//! build it, pin it and check a small tree with it.

use gate_sdk::{Location, Rule, Run};

/// The version of the release, which `gate-release-plugin` passes to the build, else the crate's own.
const VERSION: &str = match option_env!("GATE_PLUGIN_VERSION") {
    Some(version) => version,
    None => env!("CARGO_PKG_VERSION"),
};

/// Reports each Markdown file of the project that holds a tab.
#[derive(Debug, Default)]
pub struct NoTabs;

impl Rule for NoTabs {
    type Options = gate_sdk::NoOptions;
    const NAME: &'static str = "no-tabs";
    const TITLE: &'static str = "No Markdown file holds a tab";

    fn check(&self, run: &mut Run<'_, gate_sdk::NoOptions>) -> gate_sdk::Result<()> {
        let tree = run.tree();
        for path in tree.paths() {
            if !path.ends_with(".md") {
                continue;
            }
            let Some(text) = tree.text(&path) else {
                continue;
            };
            if let Some(index) = text.lines().position(|line| line.contains('\t')) {
                run.report()
                    .finding(
                        "",
                        Location::line(path.clone(), index + 1),
                        "the line holds a tab",
                    )
                    .target(path)
                    .help("write spaces");
            }
        }
        Ok(())
    }
}

gate_sdk::plugin! {
    name: "sample",
    version: VERSION,
    options: gate_sdk::NoOptions,
    rules: [NoTabs],
    generators: [],
    presets: [],
}

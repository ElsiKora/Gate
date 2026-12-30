#!/bin/sh
# whole.sh release|refuse|outside: gate-release-plugin on the synthetic product with the real cargo and the
# released core that this repository pins. Only gh is a stand-in, so nothing is published.
#
# release: publishes, then runs again for the same version, as after a release commit that could not be
#   pushed: a second build, in a temporary directory at another depth and below a cargo configuration of
#   the checkout, must give the same bytes. Once the release is committed there is nothing to do.
# refuse: gate check runs the new build, so a file that breaks its rule stops the release.
# outside: a crate that includes a file outside its directory does not build, and one that keeps the
#   path of its directory in the module is refused.
#
# It needs git, jq, rustup and cargo, and GITHUB_TOKEN with read access, which bin/gate may use.
set -eu

tests=$(cd "$(dirname "$0")" && pwd -P)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mkdir -p "$work/bin" "$work/state/releases" "$work/state/drafts" "$work/state/tags"
cp "$tests/bin/gh" "$work/bin/gh"
writes=$work/state/writes
: > "$writes"
"$tests/product.sh" "$work/product" acme/rules
cd "$work/product"

release() {
  : > "$work/output"
  PATH="$work/bin:$PATH" GITHUB_REPOSITORY=acme/rules GITHUB_OUTPUT="$work/output" \
    "$tests/../bin/gate-release-plugin" --plugin sample --crate gate/plugins/sample --version "$1"
}

wrong() {
  echo "whole.sh: $1" >&2
  exit 1
}

case ${1:-} in
  release)
    release 0.1.0
    grep -qx released=true "$work/output" || wrong "the first run released nothing"
    [ "$(grep -c . "$writes")" -eq 1 ] || wrong "the first run did not write once: $(cat "$writes")"
    published=$work/state/releases/plugin-sample-v0.1.0/sample.wasm
    grep -qx "sha256 = \"$(sha256sum < "$published" | cut -d ' ' -f 1)\"" gate.lock || wrong "gate.lock does not pin the published file"
    cp gate.toml gate.lock "$work/"

    git checkout --quiet -- gate.toml gate.lock
    git tag plugin-sample-v0.1.0
    mkdir -p .cargo "$work/another/temporary/directory"
    printf '[profile.release]\nopt-level = 1\n' > .cargo/config.toml
    TMPDIR=$work/another/temporary/directory release 0.1.0
    rm -r .cargo
    [ "$(grep -c . "$writes")" -eq 1 ] || wrong "the second run wrote: $(cat "$writes")"
    cmp gate.toml "$work/gate.toml" || wrong "the second run made another gate.toml"
    cmp gate.lock "$work/gate.lock" || wrong "the second run made another gate.lock"

    git commit --quiet --all --message "chore(release): 0.1.0"
    release 0.2.0
    grep -qx released=false "$work/output" || wrong "an unchanged crate was released"
    [ -z "$(git status --porcelain)" ] || wrong "the run with nothing to do left changes: $(git status --porcelain)"
    ;;
  refuse)
    printf 'a\ttab\n' > notes.md
    git add notes.md
    git commit --quiet --message "a file the plugin reports"
    code=0
    release 0.1.0 > "$work/said" 2>&1 || code=$?
    cat "$work/said"
    [ "$code" -eq 1 ] || wrong "exit code $code, not 1"
    grep -qF 'error[sample/no-tabs] notes.md:1:' "$work/said" || wrong "gate check did not report notes.md"
    [ ! -s "$writes" ] || wrong "it wrote: $(cat "$writes")"
    [ -z "$(git status --porcelain)" ] || wrong "it left changes: $(git status --porcelain)"
    ;;
  outside)
    echo table > shared.txt
    echo 'pub static SHARED: &str = include_str!("../../../../shared.txt");' >> gate/plugins/sample/src/lib.rs
    git add --all
    git commit --quiet --message "a crate that reads a file outside its directory"
    code=0
    release 0.1.0 > "$work/said" 2>&1 || code=$?
    cat "$work/said"
    [ "$code" -eq 1 ] || wrong "exit code $code, not 1"
    grep -qF "couldn't read" "$work/said" || wrong "the build did not miss the file"

    git reset --quiet --hard HEAD~1
    source=gate/plugins/sample/src/lib.rs
    sed 's/"the line holds a tab"/concat!("the line holds a tab ", env!("CARGO_MANIFEST_DIR"))/' "$source" > "$work/lib.rs"
    cat "$work/lib.rs" > "$source"
    git commit --quiet --all --message "a crate that keeps its path"
    code=0
    release 0.1.0 > "$work/said" 2>&1 || code=$?
    cat "$work/said"
    [ "$code" -eq 1 ] || wrong "exit code $code, not 1"
    grep -qF "the module holds the path of its build directory" "$work/said" || wrong "the path was not found"
    [ ! -s "$writes" ] || wrong "it wrote: $(cat "$writes")"
    [ -z "$(git status --porcelain)" ] || wrong "it left changes: $(git status --porcelain)"
    ;;
  *)
    echo "usage: actions/release-plugin/tests/whole.sh release|refuse|outside" >&2
    exit 2
    ;;
esac
echo "whole.sh: $1 passed"

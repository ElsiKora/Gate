#!/bin/sh
# run.sh: the scenario tests of gate-release-plugin. Each scenario is a git repository in a temporary
# directory with the synthetic crate, and stand-ins for gh, cargo, rustup, sleep and bin/gate. Nothing
# is compiled and nothing is sent anywhere, so it runs on any machine with git and jq. Scenarios share
# nothing, so several run at once.
#
# usage: actions/release-plugin/tests/run.sh [<part of a scenario's name>]
# TEST_SHELL names another POSIX shell to run the command with.
set -u

tests=$(cd "$(dirname "$0")" && pwd -P)
command=$tests/../bin/gate-release-plugin
crate=gate/plugins/sample
only=${1:-}
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
running=0
at_once=6

GIT_CONFIG_GLOBAL=/dev/null
GIT_CONFIG_NOSYSTEM=1
GIT_AUTHOR_NAME=test GIT_AUTHOR_EMAIL=test@example.invalid
GIT_COMMITTER_NAME=test GIT_COMMITTER_EMAIL=test@example.invalid
export GIT_CONFIG_GLOBAL GIT_CONFIG_NOSYSTEM GIT_AUTHOR_NAME GIT_AUTHOR_EMAIL GIT_COMMITTER_NAME GIT_COMMITTER_EMAIL

# scenario <name> <function>: runs the function in the product's repository, at a commit whose crate is
# the one of the pinned release 1.0.0.
scenario() {
  case $1 in
    *"$only"*) ;;
    *) return ;;
  esac
  case_directory=$work/$2
  state=$case_directory/state
  echo "$2 $1" >> "$work/scenarios"
  (
    mkdir -p "$case_directory/repository/bin" "$case_directory/repository/$crate" "$state/releases" "$state/drafts" "$state/checked"
    : > "$state/calls"
    : > "$state/writes"
    cp -R "$tests/bin" "$case_directory/bin"
    rm "$case_directory/bin/gate"
    cd "$case_directory/repository" || exit 1
    cp "$tests/bin/gate" bin/gate
    cp -R "$tests/crate/." "$crate/"
    rm -rf "$crate/target"
    printf '[gate]\nversion = "0.0.0"\n\n[plugins.sample]\nsource = "acme/rules:sample@1.0.0" # moved by a release\n' > gate.toml
    printf '[plugins."acme/rules:sample@1.0.0"]\nurl = "https://example.invalid"\nsha256 = "0"\n' > gate.lock
    git init --quiet --initial-branch main .
    save start
    git tag plugin-sample-v1.0.0
    "$2"
    : > "$work/$2.passed"
  ) > "$work/$2.log" 2>&1 &
  running=$((running + 1))
  if [ "$running" -eq "$at_once" ]; then
    wait
    running=0
  fi
}

# report: prints each scenario in the order of this file, with its log when it failed.
report() {
  wait
  passed=0
  failed=0
  touch "$work/scenarios"
  while read -r function text; do
    if [ -f "$work/$function.passed" ]; then
      passed=$((passed + 1))
      echo "ok   $text"
    else
      failed=$((failed + 1))
      echo "FAIL $text"
      sed 's/^/     /' "$work/$function.log"
    fi
  done < "$work/scenarios"
  echo "$passed passed, $failed failed"
  [ "$failed" -eq 0 ] && [ "$passed" -gt 0 ]
}

save() {
  git add --all && git commit --quiet --message "$1" || exit 1
}

change_crate() {
  echo "// changed" >> "$crate/src/lib.rs"
  save change
}

pin() {
  sed "s/sample@1.0.0/sample@$1/" gate.toml > "$state/gate.toml"
  cat "$state/gate.toml" > gate.toml
  save pin
}

# release [<argument>...]: runs the command for version 1.1.0 as a job would, with secrets under known
# and unknown names in its environment; sets `code` and keeps both outputs in `said`.
release() {
  cp gate.toml gate.lock "$case_directory/"
  : > "$state/output"
  : > "$state/calls"
  : > "$state/writes"
  code=0
  said=$(
    PATH="$case_directory/bin:$PATH" GITHUB_REPOSITORY=${job_repository:-acme/rules} GITHUB_TOKEN=${job_token-planted-token} \
      NPM_TOKEN=planted-npm ACTIONS_RUNTIME_TOKEN=planted-runtime ACTIONS_ID_TOKEN_REQUEST_TOKEN=planted-id \
      SOME_OTHER_NAME=planted-unknown GITHUB_ENV=$state/planted-env GITHUB_PATH=$state/planted-path \
      GITHUB_OUTPUT=$state/output \
      "${TEST_SHELL:-sh}" "$command" --plugin sample --crate "$crate" --version "${release_version:-1.1.0}" "$@" 2>&1
  ) || code=$?
  echo "$said"
}

# publish <version> <file>...: puts a release with these files there, as built from the crate now.
publish() {
  tag=plugin-sample-v$1
  mkdir -p "$state/releases/$tag"
  shift
  for file in "$@"; do
    cp "$state/built/$file" "$state/releases/$tag/$file"
  done
}

# build_once: keeps in state/built the two files the command builds from the crate now.
build_once() {
  release
  exits 0
  mv "$state/releases/plugin-sample-v1.1.0" "$state/built"
  git checkout --quiet -- gate.toml gate.lock
}

wrong() {
  echo "wrong: $1"
  exit 1
}

exits() {
  [ "$code" -eq "$1" ] || wrong "exit code $code, not $1"
}

says() {
  case $said in
    *"$1"*) ;;
    *) wrong "it does not say: $1" ;;
  esac
}

same() {
  cmp "$1" "$2" || wrong "$1 is not the same as $2"
}

files_as_before() {
  same gate.toml "$case_directory/gate.toml"
  same gate.lock "$case_directory/gate.lock"
}

writes_nothing() {
  [ ! -s "$state/writes" ] || wrong "it wrote: $(cat "$state/writes")"
}

writes() {
  [ "$(cat "$state/writes")" = "$1" ] || wrong "it wrote: $(cat "$state/writes")"
}

builds_nothing() {
  ! grep -q '^cargo build' "$state/calls" || wrong "it built the crate"
}

outputs() {
  grep -qx "$1" "$state/output" || wrong "the step's output has no line $1: $(cat "$state/output")"
}

# pinned_to_published [<version>]: gate.toml names the version, gate.lock the sha256 of the published
# file, and only the version changed in gate.toml.
pinned_to_published() {
  published=${1:-1.1.0}
  sed "s/sample@[^\"]*/sample@$published/" "$case_directory/gate.toml" | cmp - gate.toml || wrong "gate.toml is not only moved to $published"
  sum=$(sha256sum < "$state/releases/plugin-sample-v$published/sample.wasm" | cut -d ' ' -f 1)
  grep -qx "sha256 = \"$sum\"" gate.lock || wrong "gate.lock does not hold the sha256 of the published file"
  grep -qx "url = \"https://github.com/acme/rules/releases/download/plugin-sample-v$published/sample.wasm\"" gate.lock \
    || wrong "gate.lock does not hold the url of the published file"
  outputs released=true
  outputs "sha256=$sum"
}

# refused <text>: exit code 1 with the text, nothing written, both files as before.
refused() {
  exits 1
  says "$1"
  writes_nothing
  files_as_before
  [ ! -s "$state/output" ] || wrong "it wrote a step output: $(cat "$state/output")"
}

unchanged_crate() {
  release
  exits 0
  says "sample 1.0.0 is built from this crate; nothing to release"
  builds_nothing
  writes_nothing
  files_as_before
  outputs released=false
}
scenario "an unchanged crate releases nothing" unchanged_crate

other_files_changed() {
  echo text > README.md
  save readme
  release
  exits 0
  writes_nothing
  outputs released=false
}
scenario "a change outside the crate releases nothing" other_files_changed

changed_crate() {
  change_crate
  release
  exits 0
  writes "create plugin-sample-v1.1.0 sample.wasm sample.wasm.sha256 --repo=acme/rules --target=$(git rev-parse HEAD) --title=plugin-sample-v1.1.0 --notes=The sample plugin 1.1.0, built from $(git rev-parse HEAD). SHA-256 of sample.wasm: $(sha256sum < "$state/releases/plugin-sample-v1.1.0/sample.wasm" | cut -d ' ' -f 1) --latest=false"
  pinned_to_published
  (cd "$state/releases/plugin-sample-v1.1.0" && sha256sum -c sample.wasm.sha256) || wrong "the checksum file is wrong"
  order=$(cut -d ' ' -f 1,2 "$state/calls" | tr '\n' ',')
  [ "$order" = "rustup toolchain,cargo build,gate lock,gate check,gh create," ] || wrong "the order is $order"
  same gate.toml "$state/checked/gate.toml"
  same gate.lock "$state/checked/gate.lock"
  ! git status --porcelain | grep -v '^ M gate' || wrong "it left files: $(git status --porcelain)"
}
scenario "a changed crate is built, pinned, checked and published on HEAD, in this order" changed_crate

then_unchanged() {
  change_crate
  release
  exits 0
  git tag plugin-sample-v1.1.0
  save release
  release_version=1.2.0
  release
  exits 0
  says "sample 1.1.0 is built from this crate"
  writes_nothing
}
scenario "the release after a release has nothing to do" then_unchanged

pin_without_tag() {
  git tag --delete plugin-sample-v1.0.0
  release
  exits 0
  pinned_to_published
}
scenario "a pin without a tag is released" pin_without_tag

prerelease_pin() {
  pin 1.1.0-rc.1
  git tag plugin-sample-v1.1.0-rc.1
  release
  exits 0
  pinned_to_published
}
scenario "a pre-release pin of the same crate is released" prerelease_pin

prerelease_version() {
  change_crate
  release_version=1.1.0-beta.2
  release
  exits 0
  grep -q -- ' --latest=false --prerelease$' "$state/writes" || wrong "it is no pre-release: $(cat "$state/writes")"
  pinned_to_published 1.1.0-beta.2
}
scenario "a pre-release version becomes a GitHub pre-release" prerelease_version

same_file() {
  change_crate
  build_once
  publish 1.1.0 sample.wasm sample.wasm.sha256
  release
  exits 0
  writes_nothing
  pinned_to_published
}
scenario "the same published files only move the pin" same_file

different_module() {
  change_crate
  publish 1.1.0
  echo other > "$state/releases/plugin-sample-v1.1.0/sample.wasm"
  release
  refused "the release plugin-sample-v1.1.0 already holds another sample.wasm; a published file is never replaced"
  ! grep -q '^gate' "$state/calls" || wrong "it reached the pin"
}
scenario "a different published module stops before the pin moves" different_module

different_checksum() {
  change_crate
  publish 1.1.0
  echo other > "$state/releases/plugin-sample-v1.1.0/sample.wasm.sha256"
  release
  refused "the release plugin-sample-v1.1.0 already holds another sample.wasm.sha256"
  ! grep -q '^gate' "$state/calls" || wrong "it reached the pin"
}
scenario "a different published checksum file stops before the pin moves" different_checksum

# adds_missing <file present or nothing> <writes>: with only this file published, the others are added.
adds_missing() {
  change_crate
  build_once
  git tag plugin-sample-v1.1.0
  publish 1.1.0 ${1:+"$1"}
  release
  exits 0
  writes "$2"
  pinned_to_published
}
missing_module() {
  adds_missing sample.wasm.sha256 "upload plugin-sample-v1.1.0 sample.wasm --repo=acme/rules"
}
scenario "a missing module is added alone" missing_module

missing_checksum() {
  adds_missing sample.wasm "upload plugin-sample-v1.1.0 sample.wasm.sha256 --repo=acme/rules"
}
scenario "a missing checksum file is added alone" missing_checksum

missing_both() {
  adds_missing "" "upload plugin-sample-v1.1.0 sample.wasm --repo=acme/rules
upload plugin-sample-v1.1.0 sample.wasm.sha256 --repo=acme/rules"
}
scenario "both missing files are added" missing_both

tag_of_another_crate() {
  git tag plugin-sample-v1.1.0
  change_crate
  release
  refused "the tag plugin-sample-v1.1.0 exists without sample.wasm and stands on another state of gate/plugins/sample"
}
scenario "a tag on another state of the crate stops" tag_of_another_crate

release_without_local_tag() {
  change_crate
  publish 1.1.0
  release
  refused "its tag is not in this clone; fetch the tags"
}
scenario "a release whose tag the clone lacks stops when the module is missing" release_without_local_tag

draft() {
  change_crate
  publish 1.1.0
  : > "$state/drafts/plugin-sample-v1.1.0"
  release
  refused "the release plugin-sample-v1.1.0 is a draft"
}
scenario "a draft release stops" draft

unreachable() {
  change_crate
  : > "$state/unreachable"
  release
  refused "cannot read the release plugin-sample-v1.1.0"
}
scenario "a release that cannot be read is not taken for none" unreachable

refused_lock() {
  change_crate
  : > "$state/refuse-lock"
  release
  refused "gate lock failed"
}
scenario "a failed gate lock publishes nothing and puts the files back" refused_lock

refused_check() {
  change_crate
  : > "$state/refuse-check"
  release
  refused "gate check failed with the new build"
}
scenario "a failed gate check publishes nothing and puts the files back" refused_check

refused_create() {
  change_crate
  : > "$state/refuse-writes"
  release
  exits 1
  says "cannot create the release"
  files_as_before
}
scenario "a failed publication puts the files back" refused_create

# damaged <file>: the file arrives damaged.
damaged() {
  change_crate
  echo "$1" > "$state/damage"
  release
  exits 1
  says "holds $1 with another sha256 than the build"
  files_as_before
  [ ! -s "$state/output" ] || wrong "it wrote a step output"
}
damaged_module() {
  damaged sample.wasm
}
scenario "a module that arrives damaged puts the files back" damaged_module

damaged_checksum() {
  damaged sample.wasm.sha256
}
scenario "a checksum file that arrives damaged puts the files back" damaged_checksum

stays_draft() {
  change_crate
  : > "$state/create-draft"
  release
  exits 1
  says "is published but is still a draft"
  files_as_before
}
scenario "a release that stays a draft puts the files back" stays_draft

late_answer() {
  change_crate
  echo 3 > "$state/hide"
  release
  exits 0
  pinned_to_published
}
scenario "a release that GitHub shows late is waited for" late_answer

# source_lines <count> <line of gate.toml>...
source_lines() {
  count=$1
  shift
  change_crate
  printf '%s\n' "$@" > gate.toml
  save lines
  release
  refused "gate.toml must name sample in exactly one source line and has $count"
}
no_source() {
  source_lines 0 '[plugins.other]' 'source = "acme/rules:other-sample@1.0.0"' '# source = "acme/rules:sample@1.0.0"'
}
scenario "no source line, only one of another plugin and one in a comment" no_source

two_sources() {
  source_lines 2 '[plugins.sample]' 'source = "acme/rules:sample@1.0.0"' '[x]' 'source = "acme/rules:sample@1.0.1"'
}
scenario "two source lines" two_sources

inline_source() {
  change_crate
  printf '%s\n' '# source = "acme/rules:sample@1.0.0"' '[plugins]' 'git = { source = "acme/gate:git@1.0.0" }' \
    'sample = { source = "acme/rules:sample@1.0.0", options = { release = "acme/rules:sample" } }' > gate.toml
  save inline
  release
  exits 0
  printf '%s\n' '# source = "acme/rules:sample@1.0.0"' '[plugins]' 'git = { source = "acme/gate:git@1.0.0" }' \
    'sample = { source = "acme/rules:sample@1.1.0", options = { release = "acme/rules:sample" } }' | cmp - gate.toml \
    || wrong "another part of gate.toml changed"
}
scenario "the inline form moves alone" inline_source

other_repository() {
  change_crate
  job_repository=acme/product
  release
  refused "gate.toml takes sample from acme/rules, and this job runs in acme/product"
}
scenario "a plugin of another repository is refused" other_repository

no_token() {
  change_crate
  job_token=
  unset GH_TOKEN
  release
  refused "neither GITHUB_TOKEN nor GH_TOKEN is set"
}
scenario "a job without a token is refused" no_token

shallow() {
  change_crate
  git clone --quiet --depth 1 "file://$PWD" "$case_directory/shallow"
  cd "$case_directory/shallow" || exit 1
  release
  refused "the clone is shallow"
}
scenario "a shallow clone is refused" shallow

uncommitted() {
  change_crate
  echo text > "$crate/src/new.rs"
  release
  refused "gate/plugins/sample has uncommitted changes"
}
scenario "an uncommitted file in the crate is refused" uncommitted

no_toolchain() {
  git rm --quiet "$crate/rust-toolchain.toml"
  save toolchain
  release
  refused "HEAD has no gate/plugins/sample/rust-toolchain.toml"
}
scenario "a crate without its own toolchain is refused" no_toolchain

other_workspace() {
  change_crate
  pwd -P > "$state/workspace-root"
  release
  refused "gate/plugins/sample builds from files outside it (the workspace "
  builds_nothing
}
scenario "a crate of a larger workspace is refused" other_workspace

outside_dependency() {
  change_crate
  echo "$(pwd -P)/gate/plugins/sample-parts/Cargo.toml" > "$state/outside"
  release
  refused "gate/plugins/sample-parts/Cargo.toml); make it a Cargo workspace of its own"
  builds_nothing
}
scenario "a path dependency outside the crate is refused" outside_dependency

version_ignored() {
  change_crate
  : > "$state/version-ignored"
  release
  refused "the build does not hold the version 1.1.0"
}
scenario "a crate that does not report the version is refused" version_ignored

clean_environment() {
  change_crate
  release
  exits 0
  for file in rustup-env build-env; do
    ! grep planted "$state/$file" || wrong "$file holds a planted value"
    # What the command passes, what the build script adds, and what a shell sets by itself.
    names=$(sed -n 's/^\([A-Za-z_][A-Za-z0-9_]*\)=.*/\1/p' "$state/$file" \
      | grep -vxE 'PATH|HOME|TMPDIR|CARGO_HOME|RUSTUP_HOME|CARGO_TARGET_DIR|GATE_PLUGIN_VERSION|CARGO_ENCODED_RUSTFLAGS|PWD|OLDPWD|SHLVL|_|__CF_USER_TEXT_ENCODING')
    [ -z "$names" ] || wrong "$file holds other names: $names"
  done
}
scenario "the toolchain and the build get a clean environment" clean_environment

skipped_rules() {
  change_crate
  release --skip-rule git/main-history --skip-rule 'git/*'
  exits 0
  grep -qxF 'gate check --skip-rule git/main-history --skip-rule git/*' "$state/calls" || wrong "gate got: $(grep '^gate check' "$state/calls")"
}
scenario "--skip-rule reaches gate check" skipped_rules

dry_run() {
  change_crate
  release --dry-run
  exits 0
  says "would create the release plugin-sample-v1.1.0 on $(git rev-parse HEAD) with sample.wasm and sample.wasm.sha256"
  says '+source = "acme/rules:sample@1.1.0"'
  grep -q '^gate check' "$state/calls" || wrong "it did not run gate check"
  writes_nothing
  files_as_before
  outputs released=false
}
scenario "a dry run writes nothing and leaves no change" dry_run

dry_run_check() {
  change_crate
  : > "$state/refuse-check"
  release --dry-run
  refused "gate check failed with the new build"
}
scenario "a dry run fails when gate check does" dry_run_check

wrong_calls() {
  for arguments in "--version 1.1" "--version v1.1.0" "--crate ../sample" "--crate /sample" "--plugin Sample" "--skip-rule git" "--force" "--version"; do
    # shellcheck disable=SC2086 # the words are separate arguments
    release $arguments
    exits 2
    writes_nothing
    files_as_before
  done
  release_version='1.1.0
x'
  release
  exits 2
}
scenario "a wrong call has exit code 2" wrong_calls

report

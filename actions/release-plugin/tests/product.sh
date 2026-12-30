#!/bin/sh
# product.sh <directory> <owner>/<repo>: makes the repository of a synthetic product there: the Gate
# this repository pins, the synthetic crate, and a gate.toml that takes the plugin from <owner>/<repo>
# at a pre-release that was never published, so that a release has to build it.
set -eu

if [ "$#" -ne 2 ]; then
  echo "usage: actions/release-plugin/tests/product.sh <directory> <owner>/<repo>" >&2
  exit 2
fi
tests=$(cd "$(dirname "$0")" && pwd -P)
gate=$(cd "$tests/../../.." && pwd -P)

mkdir -p "$1/bin" "$1/gate/plugins/sample"
cd "$1"
cp "$gate/bin/gate" bin/gate
cp -R "$tests/crate/." gate/plugins/sample/
echo "/gate/plugins/sample/target/" > .gitignore
echo "# A synthetic product" > README.md
# The core's pins alone; the plugin's comes with the release.
awk '/^\[plugins\./ { exit } { print }' "$gate/gate.lock" > gate.lock
version=$(awk -F '"' '/^version = / { print $2; exit }' gate.lock)
cat > gate.toml <<TOML
[gate]
version = "$version"

[plugins.sample]
source = "$2:sample@0.0.0-rc.1"

[rules]
"sample/no-tabs" = "error"
TOML

git init --quiet --initial-branch main .
git config user.name test
git config user.email test@example.invalid
git config core.hooksPath /dev/null
git add --all
git commit --quiet --message "the product"

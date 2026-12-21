#!/bin/sh
set -eu
if [ "${0##*/}" = cargo-x ]; then
  cd "$(dirname "$0")/.."
  shift # Cargo passes the subcommand name first.
else
  cd "$(dirname "$0")"
fi
if [ -f .tools/env ]; then
  . ./.tools/env
  # Reuse an exact local installation without downloading it under another name.
  if [ -z "${RUSTUP_TOOLCHAIN:-}" ] && [ "$(rustup run stable rustc -V | cut -d' ' -f2)" = "$(awk -F'"' '/^channel =/ {print $2}' rust-toolchain.toml)" ]; then
    export RUSTUP_TOOLCHAIN=stable
  fi
fi
mkdir -p target
work=$(mktemp -d "$PWD/target/run.XXXXXXXX")
cleanup() {
  result=$?
  trap - EXIT
  trap '' HUP INT TERM
  if [ -d "$work/previous" ] && [ ! -e dist ]; then
    mv "$work/previous" dist
  fi
  if [ -d "$work/previous" ]; then
    echo "Previous preview preserved in $work/previous" >&2
    exit 1
  fi
  echo "Cleaning $(du -sh "$work" | cut -f1) of temporary build files" >&2
  if ! find "$work" -depth -delete || [ -e "$work" ]; then
    echo "Check remaining files in $work" >&2
    result=1
  fi
  exit "$result"
}
trap cleanup EXIT
trap 'exit 129' HUP
trap 'exit 130' INT
trap 'exit 143' TERM
available=$(df -Pk "$work" | awk 'END {print int($4/1024)}')
echo "Building in target/${work##*/} ($available MiB available)" >&2
export CARGO_TARGET_DIR="$work/output"
export CARGO_BUILD_BUILD_DIR="$CARGO_TARGET_DIR"
export CARGO_INCREMENTAL=0
if [ "${CARGO_HOME:-}" = "$PWD/.tools/cargo" ]; then
  registry="$CARGO_HOME/registry"
  export CARGO_HOME="$work/cargo"
  mkdir -p "$CARGO_HOME/registry" "$registry/cache" "$registry/index"
  for part in cache index; do
    ln -s "$registry/$part" "$CARGO_HOME/registry/$part"
  done
fi
rustc --edition=2024 tools/xtask/src/main.rs -o "$work/xtask"
"$work/xtask" "$@"
if [ "${1:-}" = preview ]; then
  # Release build files before the long-lived server starts.
  trap - EXIT
  find "$work" -depth -delete
  exec static-web-server --host 127.0.0.1 --port "${PORT:-4391}" --root dist --compression true --cache-control-headers false
fi

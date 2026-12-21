#!/bin/sh
set -eu
cd "$(dirname "$0")"
if [ -f .tools/env ]; then . ./.tools/env; fi

mode=${1:-build}
usage() {
  echo "Usage: ./build.sh [build|check|snapshot]" >&2
  exit 2
}
[ "$#" -le 1 ] || usage
case "$mode" in
  build|check) ;;
  snapshot) : "${CONTENT_DIR:?Set CONTENT_DIR to the source content directory}" ;;
  *) usage ;;
esac

# Scope cleanup to a fresh directory, never to a caller's target or Cargo home.
mkdir -p target
work=$(mktemp -d "$PWD/target/run.XXXXXXXX")
cleanup() {
  result=$?
  trap - EXIT
  trap '' HUP INT TERM
  if [ -d "$work" ]; then
    echo "Cleaning $(du -sh "$work" | cut -f1) of temporary build files" >&2
    if ! find "$work" -depth -delete || [ -e "$work" ]; then
      echo "Check remaining files in $work" >&2
      result=1
    fi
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

# The optional project-local toolchain keeps only downloads between runs.
# A normal system installation continues to manage its own shared registry.
if [ "${CARGO_HOME:-}" = "$PWD/.tools/cargo" ]; then
  registry="$CARGO_HOME/registry"
  export CARGO_HOME="$work/cargo"
  mkdir -p "$CARGO_HOME/registry" "$registry/cache" "$registry/index"
  for part in cache index; do
    ln -s "$registry/$part" "$CARGO_HOME/registry/$part"
  done
fi

if [ "$mode" = snapshot ]; then
  cargo run --locked -p homepage -- --update-snapshot "$CONTENT_DIR"
  exit 0
fi
if [ "$mode" = check ]; then
  cargo fmt --all -- --check
  cargo clippy --locked --workspace --all-targets -- -D warnings
  cargo clippy --locked -p home-browser -p timer-browser -p reading-browser -p search-browser -p comments-browser -p gallery-browser -p calendar-browser -p profile-browser -p garden-browser -p startup -p ui --target wasm32-unknown-unknown -- -D warnings
  cargo test --locked --workspace
fi

# Panic locations in WASM must not contain a home directory or random run ID.
# Use Cargo's encoded flags so checkout paths can contain spaces.
sep=$(printf '\037')
flags=${CARGO_ENCODED_RUSTFLAGS-$(printf '%s' "${RUSTFLAGS:-}" | tr ' ' '\037')}
sources="${CARGO_HOME:-$HOME/.cargo}/registry/src"
flags="${flags:+$flags$sep}--remap-path-prefix=$PWD=/site$sep--remap-path-prefix=$sources=/cargo/registry/src"
CARGO_ENCODED_RUSTFLAGS="$flags" cargo build --locked --target wasm32-unknown-unknown \
  -p startup -p home-browser -p timer-browser -p reading-browser -p search-browser -p comments-browser -p gallery-browser -p calendar-browser -p profile-browser -p garden-browser --profile web

export SITE_PKG="$work/pkg"
bind_browser_module() {
  entry=$1
  crate=$2
  shift 2
  wasm-bindgen "$@" --remove-name-section --remove-producers-section \
    --no-typescript --out-name "$entry" --out-dir "$SITE_PKG" \
    "$CARGO_TARGET_DIR/wasm32-unknown-unknown/web/$crate.wasm"
  if command -v wasm-opt >/dev/null 2>&1; then
    wasm-opt -Oz "$SITE_PKG/${entry}_bg.wasm" -o "$SITE_PKG/${entry}_bg.wasm"
  fi
}
bind_browser_module startup startup --target web
# Cargo keeps the hyphen in the binary target; the library uses an underscore.
bind_browser_module wall_layout gallery-browser --target web
bind_browser_module home home_browser --target no-modules --no-modules-global startHome
bind_browser_module timer timer_browser --target web
bind_browser_module reading reading_browser --target web
bind_browser_module search search_browser --target web
bind_browser_module comments comments_browser --target web
bind_browser_module gallery gallery_browser --target web
bind_browser_module calendar calendar_browser --target web
bind_browser_module profile profile_browser --target web
bind_browser_module garden garden_browser --target web
set --
if [ -n "${CONTENT_DIR:-}" ]; then set -- "$CONTENT_DIR"; fi
cargo run --locked -p homepage -- "$@"
cp -R static/fonts static/generated static/music static/diagrams dist/

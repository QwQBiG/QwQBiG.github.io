#!/bin/sh
set -eu
cd "$(dirname "$0")"
if [ -f .tools/env ]; then . .tools/env; fi
./build.sh
exec static-web-server --host 127.0.0.1 --port "${PORT:-4391}" --root dist --compression true --cache-control-headers false

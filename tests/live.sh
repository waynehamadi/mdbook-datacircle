#!/bin/sh
# tests/live.sh <mdbook> <mdbook-datacircle>: builds tests/book with that mdBook on the live API, serves it on
# 127.0.0.1 and reads the chapter back, then checks that a directive the API refuses stops the build, and what an API
# that can't be reached does.
set -eu
mdbook=$(realpath "$1")
export PATH="$(dirname "$(realpath "$2")"):$PATH"
tests=$(cd "$(dirname "$0")" && pwd)
work=$(mktemp -d)
serve=
trap '[ -n "$serve" ] && kill "$serve" 2>/dev/null; rm -rf "$work"' EXIT
fail() { echo "FAIL: $*" >&2; exit 1; }

mdbook-datacircle supports html || fail "supports html"
"$mdbook" --version

cp -R "$tests/book" "$work/book"
(cd "$work/book" && "$mdbook" build -d "$work/built")
page="$work/built/apis.html"
[ "$(grep -c '<table>' "$page")" -eq 5 ] || fail "5 tables in apis.html"
[ "$(grep -c 'Source: <a href="https://datacircle.dev' "$page")" -eq 5 ] || fail "5 lines crediting datacircle.dev"
grep -q '<th>Rank</th><th>Provider</th><th>Plan</th><th>Call</th><th>Score</th>' "$page" || fail "best's columns"
grep -q '<th>Provider</th><th>Plan</th><th>Score</th><th>latencyMs</th>' "$page" || fail "columns="
grep -q '<td>Apollo</td>' "$page" || fail "Apollo's plans"
grep -q 'href="https://datacircle.dev/find-email-apis/' "$page" || fail "plan pages linked"
grep -q 'put a backslash before it: {{#datacircle best email-finder}}' "$page" || fail "the escaped directive as text"
if grep -q '{{#datacircle apis' "$page"; then fail "a directive left in the page"; fi
echo "build: 5 tables, each credited"

port=$(python3 -c 'import socket; s = socket.socket(); s.bind(("127.0.0.1", 0)); print(s.getsockname()[1])')
(cd "$work/book" && exec "$mdbook" serve -n 127.0.0.1 -p "$port" -d "$work/served") >"$work/serve.log" 2>&1 &
serve=$!
tries=0
until curl -sf "http://127.0.0.1:$port/apis.html" -o "$work/served.html"; do
    tries=$((tries + 1))
    [ "$tries" -lt 120 ] || { cat "$work/serve.log" >&2; fail "mdbook serve answers"; }
    sleep 0.5
done
[ "$(grep -c '<table>' "$work/served.html")" -eq 5 ] || fail "5 tables served"
kill "$serve"
wait "$serve" 2>/dev/null || true
serve=
echo "serve: 5 tables on 127.0.0.1:$port"

cp -R "$tests/broken" "$work/broken"
if (cd "$work/broken" && "$mdbook" build -d "$work/broken-built") >"$work/broken.log" 2>&1; then
    fail "a refused directive stops the build"
fi
grep -q 'broken.md: {{#datacircle best no-such-api}}: no API has the slug no-such-api' "$work/broken.log" ||
    { cat "$work/broken.log" >&2; fail "the API's words"; }
echo "refused: the build stops in the API's words"

cp -R "$tests/book" "$work/down"
if (cd "$work/down" && DATACIRCLE_API_URL=http://127.0.0.1:9/v1 "$mdbook" build -d "$work/down-built") >"$work/down.log" 2>&1; then
    fail "an API that can't be reached stops the build"
fi
grep -q "can't reach Datacircle's API" "$work/down.log" || { cat "$work/down.log" >&2; fail "why it stopped"; }
printf 'on-error = "warn"\n' >>"$work/down/book.toml"
(cd "$work/down" && DATACIRCLE_API_URL=http://127.0.0.1:9/v1 "$mdbook" build -d "$work/down-built") >"$work/down.log" 2>&1 ||
    { cat "$work/down.log" >&2; fail "on-error = warn builds the book"; }
[ "$(grep -c 'This table is on <a href="https://datacircle.dev">Datacircle</a>' "$work/down-built/apis.html")" -eq 5 ] ||
    fail "5 lines in the tables' place"
grep -q "warning: apis.md: {{#datacircle apis email}}: can't reach" "$work/down.log" || fail "the warning"
echo "down: stops the build, or with on-error = warn builds it with a line in each table's place"

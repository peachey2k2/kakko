#!/bin/sh
# Run after building kakko.db: sh test.sh
set -eu
here=$(cd "$(dirname "$0")" && pwd)
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
cd "$tmp"

kakko() { sqlite3 -readonly "$here/kakko.db" ".param set @argv '$1'" ".read $here/kakko.sql"; }
fail() { echo "FAIL: $1"; exit 1; }
compiles() {
    rm -f "$2"
    out=$(kakko "$1") || fail "$1"
    [ -z "$out" ] || fail "not silent: $1"
    cmp "$2" "$here/curl.bin" || fail "wrong output: $1"
    [ -x "$2" ] || fail "not executable: $1"
    echo "ok: $1"
}
rejects() {
    rm -f a.out
    if err=$(kakko "$1" 2>&1); then fail "accepted: $1"; fi
    case $err in *"$2"*) ;; *) fail "wrong error for '$1': $err" ;; esac
    [ ! -e a.out ] || fail "wrote a.out: $1"
    echo "ok: rejects '$1'"
}

compiles 'x.c' a.out
compiles '-O3 -Wall -Iinclude -DX src/*.c lib/*.c -lssl -o curl' curl
compiles '-Ofast   -march=native x.c -ojoined' joined
compiles '-I include -o first x.c -o last' last
compiles '-o out -- -h' out
compiles '-I --help x.c' a.out
compiles '-' a.out
rejects '' 'no input files'
rejects '-O3 -I x.c' 'no input files'
rejects 'x.c -o' 'missing filename after -o'
kakko --version | grep -q '^kakko .*SQL' || fail version
kakko 'x.c -h' | grep -q '^Usage' || fail help
[ ! -e a.out ] || fail 'help wrote a.out'
kakko 'x.c -o curl'
./curl --version | grep -q '^curl ' || fail 'curl does not run'
echo 'all passed'

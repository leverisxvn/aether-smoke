#!/bin/sh
# The check of every version, a few minutes. The whole measuring suite is for 1.0.
#   tools/quick.sh code    tests, lint, format and shaders, all at once
#   tools/quick.sh live    one short run of each thing that moves, one after another
# Live runs use the programs in out/shell and write to results/os1100/trial.
cd "$(dirname "$0")/.." || exit 1
export PYTHONPATH=out/testlibs PYTHONUTF8=1
log=out/quick; mkdir -p $log; bad=0
say(){ if [ "$2" = 0 ]; then echo "PASS $1 $3s"; else echo "FAIL $1 $3s, see $log/$1.txt"; bad=1; fi; }
if [ "$1" = code ]; then
  start=$(date +%s)
  # Two builds at a time: each has its own folder, so neither waits for the other.
  (cargo test --release --locked && cargo test --release --locked the_clipboard_carries -- --ignored && cargo test --release --locked --features sessions) >$log/tests.txt 2>&1 & a=$!
  (for f in "" "--features sessions"; do CARGO_TARGET_DIR=out/clippy cargo clippy --release --locked --all-targets $f -- -D warnings || exit 1; done) >$log/lint.txt 2>&1 & b=$!
  cargo fmt --check >$log/format.txt 2>&1 & c=$!
  bash tools/check-shaders.sh >$log/shaders.txt 2>&1; ! grep -qE "error|exit=[1-9]" $log/shaders.txt; s=$?
  wait $a; say tests $? $(($(date +%s)-start)); wait $b; say lint $? $(($(date +%s)-start))
  wait $c; say format $? 0; say shaders $s 0
  exit $bad
fi
# The record of a lane that failed is kept, or the next run would write over it.
live(){ name=$1; shift; t=$(date +%s); timeout 150 python tools/isolated-multi.py --replace-test --trial "$@" >$log/$name.txt 2>&1; r=$?; say $name $r $(($(date +%s)-t)); [ $r = 0 ] || cat $log/$name.txt results/os1100/trial/$name/run.txt >$log/$name.failed.txt 2>/dev/null; grep -hs "^NOT TRIED" results/os1100/trial/$name/run.txt; }
live intel --vapor-intel --cadence-only
live game --game
live rooms --rooms
live blow --blow
live light --light
live open --open
live reach --reach
live files --files
live keep --keep
live spaces --spaces
live weave --weave
live snip --snip
live login --enter
live endings --endings
live resident --resident-test
live suite --suite
live apps --apps
live spam --spam --cadence-only
exit $bad

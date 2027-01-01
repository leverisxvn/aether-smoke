#!/bin/sh
# Compile every entry point of src/vapor.hlsl in parallel and print its cost.
fxc=$(ls -d "/c/Program Files (x86)/Windows Kits/10/bin/"10.*/x64/fxc.exe | tail -1)
cd "$(dirname "$0")/.." && mkdir -p out/cso
one() {
  # NAME_breath is NAME once more, for while the room breathes, NAME_airy for a body coming apart,
  # NAME_void for the room with the hole, NAME_veil for windows that change places.
  define=; case $2 in *_breath) define=/DBREATH=1;; *_airy) define=/DAIRY=1;; *_void) define=/DVOID=1;; *_veil) define=/DVEIL=1;; esac
  MSYS2_ARG_CONV_EXCL='*' "$fxc" /nologo $define /T "$1" /E "${2%_*}" /O3 /Ges /Fc "out/cso/$2.asm" /Fo "out/cso/$2.cso" src/vapor.hlsl >"out/cso/$2.log" 2>&1
  code=$?
  grep -hE "error|warning" "out/cso/$2.log" | sort -u
  echo "$2 $(grep -h 'instruction slots' "out/cso/$2.asm" 2>/dev/null) exit=$code"
}
for e in stir split relax project carry bank silk weave stage stage_breath stage_void frost haze drift; do one cs_5_0 $e & done
one vs_5_0 cover & for e in sky sky_breath sky_void condense condense_airy letters glyph shed plume plume_veil ghost ghost_veil; do one ps_5_0 $e & done
wait

$ErrorActionPreference="Stop"
$PSNativeCommandUseErrorActionPreference=$true
$root=Split-Path -Parent $PSScriptRoot
$prior=$env:PATH
$lib=$env:LIB
try {
    $env:PATH="$root\.research\kit\bin;$root\.research\llvm\bin;$prior"
    New-Item -ItemType Directory -Force "$root\out" | Out-Null
    Push-Location "$root\blood"
    try {
        blood --version
        blood build aether.main --release --opt 3 -o ../out/motion-blood.exe
        blood build aether --release --opt 3 --emit cdylib --emit-header ../out/motion.h -o ../out/motion.dll
    } finally { Pop-Location }
    $sdk=(Get-ChildItem "${env:ProgramFiles(x86)}\Windows Kits\10\Lib" -Directory | Sort-Object Name | Select-Object -Last 1).FullName
    $vs=(Get-ChildItem "$env:ProgramFiles\Microsoft Visual Studio\*\*\VC\Tools\MSVC\*" -Directory | Sort-Object Name | Select-Object -Last 1).FullName
    $env:LIB="$root\out;$sdk\um\x64;$sdk\ucrt\x64;$vs\lib\x64;$lib"
    Push-Location $root
    try {
        clang -O2 -shared -fuse-ld=lld tools/probe.c -o out/probe.dll -ld3d11 -ld3dcompiler -ldxgi -ldxguid -lpsapi
        New-Item -ItemType Directory -Force out/field-src | Out-Null
        Copy-Item blood/kernel.blood,tools/field.blood,tools/package.blood out/field-src/
        Set-Location out/field-src
        blood build aether.main --release --opt 3 -o ../field-blood.exe
    } finally { Pop-Location }
} finally { $env:PATH=$prior; $env:LIB=$lib }


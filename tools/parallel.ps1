$ErrorActionPreference='Stop'
$PSNativeCommandUseErrorActionPreference=$true
$root=Split-Path -Parent $PSScriptRoot
$before=$env:PATH
Push-Location $root
try {
    $env:PATH="$root\.research\kit\bin;$root\.research\llvm\bin;$before"
    cargo build --release --locked --bin parallel
    New-Item -ItemType Directory -Force out/parallel | Out-Null
    Copy-Item tools/parallel.blood out/parallel/
    # Pool callbacks require ordinary functions. Keep the measured math unchanged.
    Get-Content blood/kernel.blood | Where-Object { $_ -notmatch '^@export' } | Set-Content out/parallel/kernel.blood
    Copy-Item tools/parallel-package.blood out/parallel/package.blood
    Set-Location out/parallel
    blood build aether.main --release --opt 3 -o ../parallel-blood.exe
    Set-Location $root
    $rust=& ./target/release/parallel.exe
    $blood=& ./out/parallel-blood.exe
    if ([Math]::Abs([double]$rust.Split(' ')[1]-[double]$blood.Split(' ')[1]) -gt 0.000000001) {throw "Mismatch"}
    @("rust $rust","blood $blood") | Set-Content results/parallel.txt
    Get-Content results/parallel.txt
} finally {$env:PATH=$before;Pop-Location}

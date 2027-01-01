# No permission prompts. Optional integration run reads only its own synthetic toast.
param([string]$TestExe)
$ErrorActionPreference='Stop'
$base=Split-Path -Parent $PSScriptRoot
$id='AetherSmoke.Check.'+[guid]::NewGuid().ToString('N').Substring(0,12)
$stage=Join-Path $base ('out/v08/'+$id)
$exe=Join-Path $stage 'Aether Bar.exe'
Copy-Item -LiteralPath (Join-Path $base 'dist/WindowsApp') -Destination $stage -Recurse
$manifest=Join-Path $stage 'AppxManifest.xml'
[IO.File]::WriteAllText($manifest,[IO.File]::ReadAllText($manifest).Replace('AetherSmoke.Bar.Dev',$id))
if($TestExe){
    Copy-Item -LiteralPath $TestExe -Destination (Join-Path $stage 'probe.exe')
    & rustc --edition=2024 "$base/tools/workspace-fixture.rs" -o "$stage/activation.exe"
    if($LASTEXITCODE){throw 'Could not compile activation fixture'}
    [IO.File]::WriteAllText($manifest,[IO.File]::ReadAllText($manifest).Replace('Executable="Aether Bar.exe"','Executable="activation.exe"'))
}
if(Get-AppxPackage -Name $id){throw 'Unexpected duplicate test identity'}
$report=Join-Path $stage 'status.txt'
try{
    Add-AppxPackage -Register $manifest
    $p=Get-AppxPackage -Name $id
    if(!$p -or $p.InstallLocation -ne $stage){throw 'The test package was not registered at the expected location'}
    Invoke-CommandInDesktopPackage -PackageFamilyName $p.PackageFamilyName -AppId Bar -Command $exe -Args ('--probe-notifications --report "'+$report+'"')
    for($i=0;$i -lt 80 -and !(Test-Path -LiteralPath $report);$i++){Start-Sleep -Milliseconds 150}
    $line=[IO.File]::ReadAllText($report)
    if(!$line.StartsWith('Package identity true')){throw $line}
    $line
    if($TestExe){
        $trial=Join-Path $stage 'windows-test.txt'
        Invoke-CommandInDesktopPackage -PackageFamilyName $p.PackageFamilyName -AppId Bar -Command (Join-Path $stage 'probe.exe') -Args '--ignored --exact overlay::bar::inbox::windows_feed::tests::own_windows_toast'
        $ready=Join-Path $stage 'ready.txt'
        for($i=0;$i -lt 60 -and !(Test-Path -LiteralPath $ready) -and !(Test-Path -LiteralPath $trial);$i++){Start-Sleep -Milliseconds 120}
        if(Test-Path -LiteralPath $ready){
            $probe=Start-Process -FilePath "$stage/probe.exe" -ArgumentList '--ignored --exact overlay::bar::inbox::windows_feed::tests::portable_windows_toast' -WindowStyle Hidden -PassThru
            if(!$probe.WaitForExit(9000)){throw 'Portable probe timeout'}
            $portable=[IO.File]::ReadAllText("$stage/portable-read.txt")
            $portable
        }
        for($i=0;$i -lt 90 -and !(Test-Path -LiteralPath $trial);$i++){Start-Sleep -Milliseconds 160}
        $text=[IO.File]::ReadAllText($trial)
        $text
        if(!$text.StartsWith('PASS') -or !$portable.StartsWith('PASS')){throw 'Windows integration check did not pass'}
    }
} finally {
    $current=Get-AppxPackage -Name $id
    if ($current -and $current.InstallLocation -eq $stage){Remove-AppxPackage -Package $current.PackageFullName}
    if(Get-AppxPackage -Name $id){throw 'Test package still registered'}
    'Probe ended. No registered test package.'
}

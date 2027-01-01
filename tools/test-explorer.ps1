$ErrorActionPreference='Stop'
$dir=New-Item -ItemType Directory -Path (Join-Path $env:TEMP ("AetherFixture-"+[guid]::NewGuid().ToString("N")))
$shell=New-Object -ComObject Shell.Application
$before=@($shell.Windows()|ForEach-Object {$_.HWND})
try{
 $env:AETHER_FIXTURE_FOLDER=$dir.FullName
 $shell.Explore($dir.FullName)
 Start-Sleep -Milliseconds 1850
 cargo test --locked --release --bin aether-lab roundtrip_explorer -- --ignored --nocapture
 if($LASTEXITCODE){throw "Explorer capture failed"}
 foreach($win in $shell.Windows()){
    if($before -notcontains $win.HWND -and $win.Document.Folder.Self.Path -eq $dir.FullName){$win.Quit()}
 }
 Start-Sleep -Milliseconds 1000
 cargo test --locked --release --bin aether-lab roundtrip_explorer -- --ignored --nocapture
 if($LASTEXITCODE){throw "Explorer restore failed"}
}finally{
 Remove-Item Env:AETHER_FIXTURE_FOLDER
 foreach($win in $shell.Windows()){
    if($before -notcontains $win.HWND -and $win.Document.Folder.Self.Path -eq $dir.FullName){$win.Quit()}
 }
 Start-Sleep -Milliseconds 450
 $record=Join-Path $dir.FullName "desk-1-v1.json"
 if(Test-Path -LiteralPath $record){Remove-Item -LiteralPath $record}
 [IO.Directory]::Delete($dir.FullName,$false)
}
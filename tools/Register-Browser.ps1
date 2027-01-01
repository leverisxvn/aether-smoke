[CmdletBinding()]
param([switch]$Remove,[string]$ReleaseDir="dist")
$ErrorActionPreference='Stop'
$exe=(Resolve-Path "$PSScriptRoot\..\$ReleaseDir\aether-bridge.exe").Path
$file=Join-Path (Split-Path $exe) 'app.aether.sessions.json'
$keys=@('Google\Chrome','Microsoft\Edge') | ForEach-Object { "HKCU:\Software\$_\NativeMessagingHosts\app.aether.sessions" }
if($Remove){
 foreach($key in $keys){
  if((Test-Path -LiteralPath $key) -and (Get-Item -LiteralPath $key).GetValue('') -eq $file){Remove-Item -LiteralPath $key}
 }
 return
}
@{name='app.aether.sessions';description='Aether Bar';path=$exe;type='stdio';allowed_origins=@('chrome-extension://pbfnfeoencmodlmlmddolegmgaidmdjp/')} | ConvertTo-Json | Set-Content -LiteralPath $file -Encoding utf8NoBOM
foreach($key in $keys){
 if(!(Test-Path -LiteralPath $key)){New-Item -Path $key -Force | Out-Null}
 Set-Item -LiteralPath $key -Value $file
}
Write-Output 'Aether bridge registered for current user.'

# No real sessions or account data. Only change this child process's environment.
$ErrorActionPreference='Stop'
$prior=$env:LOCALAPPDATA
try {
    $fixture=Join-Path (Get-Location) ('out/test-signals-'+[guid]::NewGuid().ToString('N'))
    $null=New-Item -ItemType Directory -Force -Path $fixture
    $env:LOCALAPPDATA=$fixture
    $sender=Join-Path $PSScriptRoot Send-AetherSignal.ps1
    $record=@{timestamp=[DateTime]::UtcNow.ToString("o");payload=@{type="token_count";rate_limits=@{primary=@{used_percent=52.1}}}}
    $path=Join-Path $fixture 'test.jsonl'
    $record | ConvertTo-Json -Compress -Depth 7 | Set-Content -LiteralPath $path
    & $sender -CodexJsonl $path
    & $sender -HookProvider Codex -HookEvent PermissionRequest
    '{"rate_limits":{"five_hour":{"used_percentage":27.2}}}' | pwsh -NoProfile -File $sender -ClaudeStatus
    $root=Join-Path $fixture AetherSmoke
    if ((Get-Content -LiteralPath (Join-Path $root codex.txt)) -ne '47') {throw 'Codex sample'}
    if ((Get-Content -LiteralPath (Join-Path $root claude.txt)) -ne '72') {throw 'Claude sample'}
    if ((Get-Content -LiteralPath (Join-Path $root event.txt)) -ne 'Codex · Cần xác nhận') {throw 'Hook sample'}
    & $sender -HookProvider Claude -HookEvent Stop
    if ((Get-Content -LiteralPath (Join-Path $root event.txt)) -ne 'Claude · Đã xong lượt') {throw 'Stop sample'}
    & $sender -EventText 'Tín hiệu cục bộ'
    $items=Get-ChildItem -LiteralPath (Join-Path $root 'inbox') -File -Filter '*.signal'
    if ($items.Count -ne 3){throw "Lost concurrent events $($items.Count)"}
    if ((Get-Content -LiteralPath ($items | Sort-Object LastWriteTimeUtc | Select-Object -Last 1).FullName) -ne 'Tín hiệu cục bộ'){throw 'Invalid event'}
    'PASS  3 distinct queued signals.'
    'PASS  Codex and Claude samples, PermissionRequest and Stop. Synthetic inputs only.'
} finally { $env:LOCALAPPDATA=$prior }

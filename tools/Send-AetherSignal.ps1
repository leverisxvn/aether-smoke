# A local, one-way bridge. Nothing is installed or registered at logon.
[CmdletBinding(DefaultParameterSetName='Quota')]
param(
    [Parameter(Mandatory,ParameterSetName='Quota')]
    [ValidateSet('Codex','Claude')] [string] $Provider,
    [Parameter(Mandatory,ParameterSetName='Quota')]
    [ValidateRange(0,100)] [int] $Remaining,
    [Parameter(Mandatory,ParameterSetName='Event')]
    [ValidateLength(1,80)] [string] $EventText,
    [Parameter(Mandatory,ParameterSetName='Log')]
    [string] $CodexJsonl,
    [Parameter(Mandatory,ParameterSetName='Status')]
    [switch] $ClaudeStatus,
    [Parameter(Mandatory,ParameterSetName='Hook')]
    [ValidateSet('Codex','Claude')] [string] $HookProvider,
    [Parameter(Mandatory,ParameterSetName='Hook')]
    [ValidateSet('Stop','PermissionRequest')] [string] $HookEvent
)
$ErrorActionPreference='Stop'
$root=Join-Path $env:LOCALAPPDATA 'AetherSmoke'
$stamp=[DateTime]::UtcNow
switch ($PSCmdlet.ParameterSetName) {
    'Hook' {
        # This notification never authorizes or rejects actions.
        $value=if ($HookEvent -eq 'Stop') { "$HookProvider · Đã xong lượt" } else { "$HookProvider · Cần xác nhận" }
        $name='event.txt'
    }
    'Status' {
        $status=[Console]::In.ReadToEnd() | ConvertFrom-Json -ErrorAction Stop
        $window=$status.rate_limits.five_hour
        if ($null -eq $window.used_percentage -or [double]$window.used_percentage -lt 0 -or [double]$window.used_percentage -gt 100) {return}
        if ($window.resets_at -and $window.resets_at -le [DateTimeOffset]::UtcNow.ToUnixTimeSeconds()) {return}
        $value=[int][Math]::Floor(100.0-[double]$window.used_percentage)
        $name='claude.txt'
    }
    'Log' {
        # Only a file explicitly selected by the caller. Discard text and session details.
        $inputFile=Get-Item -LiteralPath $CodexJsonl -ErrorAction Stop
        if ($inputFile.PSIsContainer -or $inputFile.Extension -ne '.jsonl') { throw 'Select a Codex JSONL file.' }
        $value=$null
        foreach ($line in (Get-Content -LiteralPath $inputFile.FullName -Tail 400 -Encoding utf8)) {
            if ($line -notmatch '"token_count"' -or $line -notmatch '"rate_limits"') { continue }
            try {
                $record=ConvertFrom-Json -InputObject $line -ErrorAction Stop
                if ($record.payload.type -ne 'token_count') { continue }
                $limits=$record.payload.rate_limits
                if ($limits.limit_id -and $limits.limit_id -ne 'codex') { continue }
                $used=$limits.primary.used_percent
                if ($null -eq $used -or [double]$used -lt 0 -or [double]$used -gt 100) { continue }
                $time=([DateTimeOffset]$record.timestamp).UtcDateTime
                if ($time -gt [DateTime]::UtcNow -or $time -lt [DateTime]::UtcNow.AddHours(-1)) { continue }
                if ($limits.primary.resets_at -and $limits.primary.resets_at -le [DateTimeOffset]::UtcNow.ToUnixTimeSeconds()) { continue }
                $stamp=$time
                $value=[int][Math]::Floor(100.0-[double]$used)
            } catch { continue }
        }
        if ($null -eq $value) { throw 'No recent primary Codex quota sample in the last 400 records.' }
        $name='codex.txt'
    }
    'Quota' { $value=$Remaining; $name=$Provider.ToLowerInvariant()+'.txt' }
    'Event' { $value=$EventText -replace '[\r\n\t]',' '; $name='event.txt' }
}
$null=New-Item -ItemType Directory -Path $root -Force
$dest=Join-Path $root $name
$id=[guid]::NewGuid().ToString('N')
$temp=Join-Path $root "$id.tmp"
$encoding=[Text.UTF8Encoding]::new($false)
[System.IO.File]::WriteAllText($temp,[string]$value,$encoding)
[System.IO.File]::SetLastWriteTimeUtc($temp,$stamp)
if ($name -eq 'event.txt') {
    $inbox=Join-Path $root 'inbox'
    $null=New-Item -ItemType Directory -Path $inbox -Force
    $pending=Join-Path $root "$id.pending"
    [System.IO.File]::Copy($temp,$pending)
    [System.IO.File]::Move($pending,(Join-Path $inbox "$id.signal"))
    $items=Get-ChildItem -LiteralPath $inbox -File -Filter '*.signal' | Where-Object Name -Match '^[0-9a-f]{32}\.signal$' | Sort-Object LastWriteTimeUtc -Descending
    $i=0
    foreach($file in $items){
        if ((++$i -gt 32) -or $file.LastWriteTimeUtc -lt [datetime]::UtcNow.AddSeconds(-45)){
            [IO.File]::Delete($file.FullName)
        }
    }
}
[System.IO.File]::Move($temp,$dest,$true)

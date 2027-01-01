[CmdletBinding()]
param(
    [Parameter(Mandatory)][ValidateSet('Manual','Auto','Eco')][string]$Mode,
    [string]$Directory = (Join-Path $PSScriptRoot 'aether-tabs')
)
$ErrorActionPreference = 'Stop'
$path = Join-Path $Directory 'manifest.json'
$manifest = Get-Content -LiteralPath $path -Raw | ConvertFrom-Json -AsHashtable
if ($manifest.name -ne 'Aether · Sessions') { throw 'Unexpected extension manifest' }
$manifest.Remove('version_name')
if ($Mode -eq 'Eco') { $manifest['version_name'] = "$($manifest.version) Eco" }
if ($Mode -ne 'Auto') {
    $manifest.Remove('background')
} else {
    $manifest['background'] = @{service_worker='sessions.js'}
}
$manifest | ConvertTo-Json -Depth 8 | Set-Content -LiteralPath $path -Encoding utf8NoBOM
Write-Output "Aether Sessions $Mode. Reload the extension in each linked profile."

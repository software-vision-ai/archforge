#!/usr/bin/env pwsh
param([Parameter(Mandatory = $true)][string]$Wxs)

$ErrorActionPreference = 'Stop'
$text = Get-Content $Wxs -Raw
$ids = @([regex]::Matches($text, '<Icon\s+Id="([^"]+)"') | ForEach-Object { $_.Groups[1].Value })
$bad = @($ids | Where-Object { $_ -notmatch '\.(ico|exe)$' })
if ($bad.Count -gt 0) {
    Write-Error "icon identifiers without an extension in ${Wxs}: $($bad -join ', ')"
    exit 1
}
Write-Output "check-icons: $($ids.Count) icon identifier(s), all with an extension"

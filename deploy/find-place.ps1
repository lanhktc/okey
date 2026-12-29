#requires -Version 7
<#
.SYNOPSIS
  Says which function and line a place in a failure report is: okey.exe+1A2B. See
  deploy\TRA-BAO-LOI.md.

.DESCRIPTION
  Reads dist\OKey-<version>-symbols.zip, which deploy\package.ps1 made together with that version.
  Prints the innermost function first; the ones below it are those it was put into by the compiler.
  Changes nothing.

.PARAMETER Place
  From the report, with or without "okey.exe+".

.PARAMETER Version
  From the report, for example 0.1.0; for a trial package 0.1.0-trial.

.PARAMETER Symbols
  The ZIP with the symbols, when it is not in dist\.

.PARAMETER Program
  The okey.exe that failed, if you have it: checks that the symbols belong to it.

.EXAMPLE
  deploy\find-place.ps1 okey.exe+1A2B 0.1.0
#>
param(
    [Parameter(Mandatory)] [string] $Place,
    [Parameter(Mandatory)] [string] $Version,
    [string] $Symbols,
    [string] $Program
)
$ErrorActionPreference = 'Stop'
if ($Place -notmatch '^\s*(?:okey\.exe\+)?(?:0x)?([0-9A-Fa-f]{1,8})\s*$') { throw "'$Place' is not a place like okey.exe+1A2B" }
$offset = [Convert]::ToUInt32($Matches[1], 16)
if (-not $Symbols) { $Symbols = Join-Path (Split-Path $PSScriptRoot -Parent) "dist\OKey-$Version-symbols.zip" }
if (-not (Test-Path $Symbols)) { throw "$Symbols is not there: a place can only be found with the symbols made together with that version" }

$archive = [IO.Compression.ZipFile]::OpenRead((Resolve-Path $Symbols).Path)
try {
    $entry = $archive.GetEntry('okey.map')
    if (-not $entry) { throw "$Symbols has no okey.map" }
    $reader = [IO.StreamReader]::new($entry.Open())
    try { $about, $lines, $places = $reader.ReadToEnd() -split "`n`n", 3 } finally { $reader.Dispose() }
} finally { $archive.Dispose() }
$about = $about -split "`n"
if ($about[0] -ne 'OKey symbol map 1') { throw "$Symbols is of another kind: '$($about[0])'" }
$facts = @{}
$about | Select-Object -Skip 1 | ForEach-Object { $key, $value = $_ -split ' ', 2; $facts[$key] = $value }
if ($facts.version -ne $Version) { throw "$Symbols is about $($facts.version), not $Version" }
if ($Program -and (Get-FileHash $Program -Algorithm SHA256).Hash -ne $facts.sha256) { throw "$Program is not the program these symbols were made with" }
$start, $end = $facts.code -split ' ' | ForEach-Object { [Convert]::ToUInt32($_, 16) }
if ($offset -lt $start -or $offset -ge $end) { throw "okey.exe+$($offset.ToString('X')) is not in the code of the program ($($facts.code -replace ' ', ' to '))" }

# The last place that begins at the offset or before it.
$places = $places.TrimEnd("`n") -split "`n"
$low = 0; $high = $places.Count - 1
while ($low -lt $high) {
    $middle = [int][Math]::Ceiling(($low + $high) / 2)
    if ([Convert]::ToUInt32(($places[$middle] -split "`t")[0], 16) -le $offset) { $low = $middle } else { $high = $middle - 1 }
}
$lines = $lines -split "`n"
Write-Host "okey.exe+$($offset.ToString('X')) in OKey $Version (SHA-256 $($facts.sha256.Substring(0, 12))...)"
foreach ($number in ($places[$low] -split "`t")[1] -split ' ') {
    $function, $line = $lines[[int]$number] -split "`t"
    # Text and no table: PowerShell would cut a long one off where the line number is.
    # The compiler was told to call the folder of the project "okey".
    "$($line -replace '^okey\\', '')`n    $function"
}

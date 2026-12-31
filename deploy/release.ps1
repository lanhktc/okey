#requires -Version 7
<#
.SYNOPSIS
  Puts the signature you made and the text it belongs to together as okey-update.txt, then
  checks the whole update with the code OKey itself uses.

.DESCRIPTION
  Runs after deploy\package.ps1. In between you sign, in your own terminal, with your own key:

    minisign -S -s <folder of your keys>\okey.key -m dist\OKey-<version>-update\okey-update.toml dist\OKey-<version>.sha256

  The key comes before the files: behind them minisign takes no notice of it.

  The first one is for updates inside OKey. The second one covers the ZIP, for people who
  download by hand. The key is an Ed25519 key (minisign -G -E): OKey knows no other kind.

  This script never asks for the key or its password. It uploads nothing; at the end it says
  which files belong to the release on GitHub. Its tag is "v<version>", and it is not marked as
  a pre-release: OKey asks for the latest release, and GitHub leaves pre-releases out.

.PARAMETER TrialKey
  A public key made for trying this script. The result must not be given to anybody.
#>
param([string] $TrialKey)
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $false
$root = Split-Path $PSScriptRoot -Parent
Set-Location $root
$metadata = cargo metadata --format-version 1 --locked --no-deps | ConvertFrom-Json
if ($LASTEXITCODE) { throw 'cargo metadata failed' }
$version = ($metadata.packages | Where-Object name -eq 'okey').version
$name = "OKey-$version$(if ($TrialKey) { '-trial' })"
$update = Join-Path $root "dist\$name-update"
$text = Join-Path $update 'okey-update.toml'
$signature = "$text.minisig"
$list = Join-Path $root "dist\$name.sha256"
$zip = Join-Path $root "dist\$name-x64.zip"
if (-not (Test-Path $text)) { throw "$text is not there: run deploy\package.ps1 first" }
if (-not (Test-Path $signature)) { throw "$signature is not there: sign the text first, see Get-Help deploy\release.ps1" }
if (-not $TrialKey) {
    cargo run --quiet --locked -p software-update --example check_release -- ready
    if ($LASTEXITCODE) { throw 'this version is not ready to be released' }
}

$lines = @([IO.File]::ReadAllLines($signature) | Where-Object { $_ })
if ($lines.Count -ne 4) { throw "$signature is no signature: $($lines.Count) lines instead of 4" }
$bytes = [Text.Encoding]::UTF8.GetBytes(($lines -join "`n") + "`n") + [IO.File]::ReadAllBytes($text)
$result = Join-Path $update 'okey-update.txt'
[IO.File]::WriteAllBytes($result, $bytes)
[string[]] $key = @($TrialKey | Where-Object { $_ })
cargo run --quiet --locked -p software-update --example check_release -- folder $update $version @key
if ($LASTEXITCODE) {
    # Nothing that OKey would refuse is left lying around with this name.
    Remove-Item $result
    throw 'OKey would refuse this update'
}

# The ZIP: what its signed list says, and inside exactly the files that were signed above.
cargo run --quiet --locked -p software-update --example check_release -- signature $list @key
if ($LASTEXITCODE) { throw "sign $list too, see Get-Help deploy\release.ps1" }
foreach ($line in Get-Content $list) {
    $sum, $file = $line -split '  ', 2
    if ((Get-FileHash (Join-Path $root "dist\$file") -Algorithm SHA256).Hash -ne $sum) { throw "$file is not the one in $list" }
}
$archive = [IO.Compression.ZipFile]::OpenRead($zip)
try {
    $names = @($archive.Entries | ForEach-Object { $_.FullName -replace '\\', '/' } | Sort-Object)
    $expected = @('HUONG-DAN.txt', 'LICENSE.txt', 'THIRD-PARTY.txt', 'okey-net.exe', 'okey.exe', 'okey.portable' | ForEach-Object { "OKey/$_" } | Sort-Object)
    if (Compare-Object $names $expected) { throw "$zip holds other files: $($names -join ', ')" }
    foreach ($entry in $archive.Entries | Where-Object Name -ne 'okey.portable') {
        $stream = $entry.Open()
        try { $sum = (Get-FileHash -InputStream $stream -Algorithm SHA256).Hash } finally { $stream.Dispose() }
        if ($sum -ne (Get-FileHash (Join-Path $update $entry.Name) -Algorithm SHA256).Hash) { throw "$($entry.Name) in the ZIP is not the one that was signed" }
    }
} finally { $archive.Dispose() }

Write-Host "== upload to the release v$version, exactly these files:"
$files = 'okey-update.txt', 'okey.exe', 'okey-net.exe', 'LICENSE.txt', 'THIRD-PARTY.txt', 'HUONG-DAN.txt' | ForEach-Object { Join-Path $update $_ }
$files += "$name-x64.zip", "$name-src.zip", "$name.sha256", "$name.sha256.minisig" | ForEach-Object { Join-Path $root "dist\$_" }
foreach ($file in $files) { if (-not (Test-Path $file)) { throw "$file is not there" }; Write-Host "  $file" }
if ($TrialKey) { Write-Host 'TRIAL: do not give these files to anybody.' }
else { Write-Host "== tag v$version, NOT marked as a pre-release: otherwise nobody is offered this version" }

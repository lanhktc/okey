#requires -Version 7
<#
.SYNOPSIS
  Builds the ZIP that is given to people: OKey-<version>-x64.zip, its checksum, the source code
  that goes with it, and the folder OKey-<version>-update with the
  single files and the text to sign for updates.
  Also OKey-<version>-symbols.zip, to find places of failure reports with deploy\find-place.ps1:
  not for anybody else, and needed as long as somebody uses this version.

.DESCRIPTION
  About 5 minutes. Writes only to dist\ and target\package\. Uploads nothing, signs nothing,
  changes no version.
  Stops when something is not committed, a check fails, or the program contains a path or the
  name of the person who built it.

.PARAMETER Trial
  For trying the script: allows uncommitted changes and skips the tests. The files are named
  "-trial" and must not be given to anybody.
#>
param([switch] $Trial)
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $false
$root = Split-Path $PSScriptRoot -Parent
Set-Location $root
function Invoke-Step([string] $what, [scriptblock] $do) {
    Write-Host "== $what"
    & $do
    if ($LASTEXITCODE) { throw "$what failed ($LASTEXITCODE)" }
}

# Cargo would then ignore the flags below and those of .cargo\config.toml.
if ($env:RUSTFLAGS -or $env:CARGO_ENCODED_RUSTFLAGS) { throw 'RUSTFLAGS is set: start a shell without it' }
$changes = git status --porcelain
if ($changes -and -not $Trial) { throw "not committed:`n$($changes -join "`n")" }
$metadata = cargo metadata --format-version 1 --locked --filter-platform x86_64-pc-windows-msvc | ConvertFrom-Json
if ($LASTEXITCODE) { throw 'cargo metadata failed' }
$okey = $metadata.packages | Where-Object name -eq 'okey'
$net = $metadata.packages | Where-Object name -eq 'okey-net'
if ($net.version -ne $okey.version) { throw "okey is $($okey.version), okey-net is $($net.version)" }
$name = "OKey-$($okey.version)$(if ($Trial) { '-trial' })"

# Two different files with one name must not go around.
$given = Join-Path $root "dist\$name-x64.zip"
if ((Test-Path $given) -and -not $Trial) { throw "$given is there already: raise the version, or move it away if nobody has it" }

if (-not $Trial) {
    Invoke-Step 'format' { cargo fmt --check }
    Invoke-Step 'lint' { cargo clippy --workspace --all-targets --locked -- -D warnings }
    Invoke-Step 'tests' { cargo nextest run --workspace --locked }
    Invoke-Step 'dependencies' { cargo deny check }
}

# Whatever tells who built it must not be in the files: also not the name of the home folder,
# which can differ from the name of the account. Git may know one name for this project and
# another one for everything else on this computer: neither belongs in the files.
$git = (git config user.name), (git config user.email), (git config --global user.name), (git config --global user.email)
# The account OKey is published under is in the program on purpose: the link on the widget.
$published = 'lanhktc'
$private = @($env:USERNAME, $env:COMPUTERNAME, $HOME, $root, "Users\$(Split-Path $HOME -Leaf)") + $git |
    Where-Object { $_ -and $_ -ne $published } | ForEach-Object { $_; $_ -replace '\\', '/'; $_ -replace '\\', '\\' } | Sort-Object -Unique
function Assert-NothingPrivate([IO.FileInfo[]] $files) {
    foreach ($file in $files) {
        $bytes = [IO.File]::ReadAllBytes($file)
        # UTF-16 can start at an even or an odd place.
        $contents = [Text.Encoding]::UTF8.GetString($bytes), [Text.Encoding]::Unicode.GetString($bytes), [Text.Encoding]::Unicode.GetString($bytes, 1, [Math]::Max($bytes.Length - 1, 0))
        foreach ($p in $private) {
            if ($contents | Where-Object { $_.Contains($p, [StringComparison]::OrdinalIgnoreCase) }) { throw "$($file.Name) contains '$p'" }
        }
    }
}

# --- Program: paths of this computer are replaced, they would tell who built it.
$cargoHome = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { Join-Path $HOME '.cargo' }
$flags = @("--remap-path-prefix=$cargoHome=cargo", "--remap-path-prefix=$root=okey") | ForEach-Object { "'$_'" }
$config = "target.x86_64-pc-windows-msvc.rustflags=[$($flags -join ',')]"
Invoke-Step 'build' { cargo build --release --locked -p okey -p okey-net --target-dir target\package --config $config }
$exe = Join-Path $root 'target\package\release\okey.exe'
$netExe = Join-Path $root 'target\package\release\okey-net.exe'
$limits = @{ $exe = 1.5MB; $netExe = 0.3MB }
foreach ($program in $exe, $netExe) {
    $text = [Text.Encoding]::Latin1.GetString([IO.File]::ReadAllBytes($program))
    foreach ($library in 'VCRUNTIME140', 'api-ms-win-crt-') {
        if ($text.Contains($library, [StringComparison]::OrdinalIgnoreCase)) { throw "$program needs $library" }
    }
    $length = (Get-Item $program).Length
    if ($length -gt $limits[$program]) { throw "$program is larger than $($limits[$program] / 1MB) MB: $length" }
    $version = (Get-Item $program).VersionInfo
    if ($version.ProductVersion -ne $okey.version -or $version.ProductName -ne 'OKey') { throw "version information of ${program}: '$($version.ProductName)' '$($version.ProductVersion)'" }
}
$size = (Get-Item $exe).Length + (Get-Item $netExe).Length
# Of exactly this okey.exe: building again gives another one, with other places.
$map = Join-Path $root 'target\package\okey.map'
Invoke-Step 'symbols' { & "$PSScriptRoot\symbol-map.ps1" -Program $exe -Version $name.Substring(5) -Out $map }
Assert-NothingPrivate (Get-Item $map)

# --- Licenses of what is inside the program: libraries that run, not the tools that built it.
function Get-Libraries {
    $byId = @{}; $metadata.packages | ForEach-Object { $byId[$_.id] = $_ }
    $nodes = @{}; $metadata.resolve.nodes | ForEach-Object { $nodes[$_.id] = $_ }
    $seen = [Collections.Generic.HashSet[string]]::new(); $queue = [Collections.Generic.Queue[string]]::new(); $queue.Enqueue($okey.id); $queue.Enqueue($net.id)
    while ($queue.Count) {
        $id = $queue.Dequeue()
        if (-not $seen.Add($id)) { continue }
        foreach ($d in $nodes[$id].deps) {
            $isUsed = $d.dep_kinds | Where-Object { $null -eq $_.kind }
            $isMacro = $byId[$d.pkg].targets | Where-Object { $_.kind -contains 'proc-macro' }
            if ($isUsed -and -not $isMacro) { $queue.Enqueue($d.pkg) }
        }
    }
    $seen | ForEach-Object { $byId[$_] } | Where-Object source | Sort-Object name
}
function Get-LicenseText($library) {
    $folder = Split-Path $library.manifest_path -Parent
    $files = @(Get-ChildItem $folder -File | Where-Object Name -match '^(LICEN[CS]E|COPYING)')
    # Of a choice of licenses, MIT is the one OKey uses.
    $mit = @($files | Where-Object Name -match 'MIT')
    $files = if ($mit) { $mit } else { $files }
    if (-not $files) { throw "$($library.name) has no license file" }
    ($files | ForEach-Object { (Get-Content $_ -Raw -Encoding utf8).Trim() }) -join "`r`n`r`n"
}
$notices = [Text.StringBuilder]::new()
[void]$notices.AppendLine('OKey contains these libraries. OKey itself is under the GPL-3.0-or-later, see LICENSE.txt.')
$rustNotice = Join-Path (rustc --print sysroot) 'share\doc\rust\licenses\MIT.txt'
if (-not (Test-Path $rustNotice)) { throw "the license of the Rust standard library is not at $rustNotice" }
[void]$notices.AppendLine("`r`n$('=' * 72)`r`nRust standard library  (MIT OR Apache-2.0)  https://github.com/rust-lang/rust`r`n$('-' * 72)")
[void]$notices.AppendLine("Copyright (c) The Rust Project Contributors`r`n`r`n$((Get-Content $rustNotice -Raw).Trim())")
# Its outline is in `mark.rs`; no library brings it.
[void]$notices.AppendLine("`r`n$('=' * 72)`r`nOcticons, the icon mark-github  (MIT)  https://github.com/primer/octicons`r`n$('-' * 72)")
[void]$notices.AppendLine("Copyright (c) GitHub Inc.`r`n`r`n$((Get-Content $rustNotice -Raw).Trim())")
$groups = Get-Libraries | Group-Object { (Get-LicenseText $_) -replace '\s+', ' ' }
foreach ($g in $groups) {
    [void]$notices.AppendLine("`r`n$('=' * 72)")
    foreach ($l in $g.Group) { [void]$notices.AppendLine("$($l.name) $($l.version)  ($($l.license))  $($l.repository)") }
    [void]$notices.AppendLine("$('-' * 72)`r`n$(Get-LicenseText $g.Group[0])")
}

# --- Files.
$dist = Join-Path $root 'dist'; $stage = Join-Path $root 'target\package\stage'
New-Item -ItemType Directory -Force $dist | Out-Null
if (Test-Path $stage) { Remove-Item -Recurse -Force $stage }
$folder = New-Item -ItemType Directory "$stage\OKey"
Copy-Item $exe, $netExe $folder
Set-Content "$folder\okey.portable" 'This file keeps the data of OKey in this folder. Do not delete it.' -Encoding ascii
[IO.File]::WriteAllText("$folder\THIRD-PARTY.txt", ($notices.ToString() -replace "(?<!`r)`n", "`r`n"), [Text.UTF8Encoding]::new($true))
foreach ($pair in @('LICENSE', 'LICENSE.txt'), @('deploy\HUONG-DAN.txt', 'HUONG-DAN.txt')) {
    $content = (Get-Content (Join-Path $root $pair[0]) -Raw -Encoding utf8) -replace '\{version\}', $okey.version -replace "(?<!`r)`n", "`r`n"
    [IO.File]::WriteAllText("$folder\$($pair[1])", $content, [Text.UTF8Encoding]::new($true))
}
# Same commit, same dates.
$date = [DateTimeOffset]::Parse((git log -1 --format=%cI)).UtcDateTime
Get-ChildItem $folder -File | ForEach-Object { $_.LastWriteTimeUtc = $date }
Assert-NothingPrivate (Get-ChildItem $folder -File)
# Scanned before anything is packed; the scanners only report. Defender does not run where
# another product protects the computer.
$defender = "$env:ProgramFiles\Windows Defender\MpCmdRun.exe"
$eset = "$env:ProgramFiles\ESET\ESET Security\ecls.exe"
$isDefenderOn = try { (Get-MpComputerStatus -ErrorAction Stop).AMServiceEnabled } catch { $false }
if ($isDefenderOn) {
    $scanner = 'Windows Defender'
    & $defender -Scan -ScanType 3 -File $folder.FullName -DisableRemediation | Out-Null
} elseif (Test-Path $eset) {
    $scanner = 'ESET'
    & $eset /clean-mode=none /no-quarantine /no-log-console $folder.FullName | Out-Null
} else { $scanner = $null; $global:LASTEXITCODE = 0 }
if ($LASTEXITCODE) { throw "$scanner did not finish or found something: code $LASTEXITCODE" }
$scan = if ($scanner) { "$scanner found nothing" } else { 'NOT SCANNED: no scanner found' }
$zip = Join-Path $dist "$name-x64.zip"
if (Test-Path $zip) { Remove-Item $zip }
Compress-Archive $folder $zip -CompressionLevel Optimal
# Beside the ZIP, never in it.
(Get-Item $map).LastWriteTimeUtc = $date
$symbols = Join-Path $dist "$name-symbols.zip"
Compress-Archive $map $symbols -CompressionLevel Optimal -Force
# What is needed to build the program; the notes of the project are not part of it.
$source = Join-Path $dist "$name-src.zip"
$parts = '.cargo', '.config', 'Cargo.toml', 'Cargo.lock', 'LICENSE', 'README.md', 'crates', 'deny.toml', 'deploy', 'docs', 'rust-toolchain.toml'
# A trial may run before the newest files are committed: it takes what the last commit has.
if ($Trial) { $parts = $parts | Where-Object { git ls-tree HEAD -- $_ } }
Invoke-Step 'source code' { git archive --format=zip "--prefix=OKey-$($okey.version)-src/" -o $source HEAD -- @parts }
$unpacked = Join-Path $stage 'source'
Expand-Archive $source $unpacked
Assert-NothingPrivate (Get-ChildItem $unpacked -File -Recurse -Force)
# --- Update: the same files one by one, and the text that says what they are. Not signed here:
# the key never comes near this script (deploy\release.ps1 goes on from here).
$update = Join-Path $dist "$name-update"
if (Test-Path $update) { Remove-Item -Recurse -Force $update }
New-Item -ItemType Directory $update | Out-Null
$files = 'okey.exe', 'okey-net.exe', 'LICENSE.txt', 'THIRD-PARTY.txt', 'HUONG-DAN.txt'
$files | ForEach-Object { Copy-Item "$folder\$_" $update }
$notes = (Get-Content "$PSScriptRoot\THAY-DOI.toml" -Raw -Encoding utf8) -replace "`r`n", "`n"
if ($notes -notmatch "(?m)^# Phiên bản: $([regex]::Escape($okey.version))$") { throw "deploy\THAY-DOI.toml is not about $($okey.version)" }
$notes = ($notes -split "`n" | Where-Object { $_ -notmatch '^#' }) -join "`n"
$text = "format = 1`nproduct = `"OKey`"`nversion = `"$($okey.version)`"`ndate = `"$(Get-Date -Format 'yyyy-MM-dd')`"`n$notes"
foreach ($file in $files) {
    $item = Get-Item "$update\$file"
    $text += "`n[[file]]`nname = `"$file`"`nsize = $($item.Length)`nsha256 = `"$((Get-FileHash $item -Algorithm SHA256).Hash.ToLower())`"`n"
}
[IO.File]::WriteAllText("$update\okey-update.toml", $text, [Text.UTF8Encoding]::new($false))
Assert-NothingPrivate (Get-Item "$update\okey-update.toml")
Invoke-Step 'text to sign' { cargo run --quiet --locked -p software-update --example check_release -- text "$update\okey-update.toml" }

$sums = foreach ($f in $zip, $source) { "$((Get-FileHash $f -Algorithm SHA256).Hash.ToLower())  $(Split-Path $f -Leaf)" }
# Unix line ends: "sha256sum -c" would take a CR as part of the file name.
Set-Content (Join-Path $dist "$name.sha256") (($sums -join "`n") + "`n") -Encoding ascii -NoNewline

Write-Host "== $scan"
Write-Host "== keep a copy of $symbols, do not upload it"
Write-Host "== done, both programs $size bytes"; $sums | ForEach-Object { Write-Host $_ }
if ($Trial) { Write-Host 'TRIAL: do not give these files to anybody.' }
cargo run --quiet --locked -p software-update --example check_release -- ready
if ($LASTEXITCODE) { Write-Host 'This version cannot update itself and does not connect: see the line above.' }
else { Write-Host "Next: sign $update\okey-update.toml and $name.sha256 in your own terminal, then run deploy\release.ps1" }
exit 0

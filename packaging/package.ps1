# Collects a release build with the parts of GStreamer it needs and packs the setup.
#
#   cargo build --release --locked -p musubi
#   packaging/package.ps1 0.10.5
#
# Needs GStreamer (GSTREAMER_1_0_ROOT_MSVC_X86_64), Visual Studio and WiX 3.14. Produces
# in dist/: the setup under its versioned and its version-less name, a .sha256 file for each,
# and notes.md with the CHANGELOG section of that version.
param(
    [Parameter(Mandatory)][string]$Version,
    # Also builds dist/next/musubi.msi, the same files as a newer version, to test updates.
    [switch]$WithNext
)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
Set-Location (Join-Path $PSScriptRoot '..')

$crate = [regex]::Match((Get-Content Cargo.toml -Raw), '(?m)^version = "(.+?)"').Groups[1].Value
if ($Version -ne $crate) { throw "Version $Version does not match Cargo.toml ($crate)" }

$changelog = Get-Content CHANGELOG.md -Raw -Encoding utf8
$section = "(?ms)^## \[$([regex]::Escape($Version))\][^\n]*\n(.*?)(?=^## \[|^\[[^\]]+\]: |\z)"
$notes = [regex]::Match($changelog, $section).Groups[1].Value.Trim()
if (-not $notes) { throw "CHANGELOG.md has no section for $Version" }

$gst = $env:GSTREAMER_1_0_ROOT_MSVC_X86_64
if (-not $gst) { throw 'GSTREAMER_1_0_ROOT_MSVC_X86_64 is not set' }

# What playbin needs for the files a Jellyfin server has. Named one by one: plugins under
# the GPL, such as x264, must not get in.
$plugins = @(
    'coreelements', 'typefindfunctions', 'playback', 'app', 'autodetect', 'gio', 'soup'
    'matroska', 'isomp4', 'avi', 'asf', 'mpegtsdemux', 'mpegpsdemux', 'flv', 'ogg', 'wavparse'
    'id3demux', 'apetag', 'icydemux', 'hls', 'adaptivedemux2', 'subparse', 'assrender', 'pango'
    'audioparsers', 'videoparsersbad', 'libav', 'dav1d', 'opus', 'opusparse', 'vorbis', 'flac'
    'mpg123', 'vpx', 'audioconvert', 'audioresample', 'volume', 'videoconvertscale'
    'videofilter', 'deinterlace', 'd3d11', 'dvdsub', 'dvdspu', 'dvbsuboverlay', 'wasapi2', 'wasapi', 'directsound'
)

$stage = 'dist/stage'
if (Test-Path dist) { Remove-Item dist -Recurse -Force }
New-Item -ItemType Directory "$stage/bin", "$stage/lib/gstreamer-1.0", "$stage/lib/gio/modules", "$stage/licenses" | Out-Null
Copy-Item target/release/musubi.exe, target/release/musubi-cli.exe "$stage/bin"
$missing = @()
foreach ($plugin in $plugins) {
    $file = "$gst/lib/gstreamer-1.0/gst$plugin.dll"
    if (Test-Path $file) { Copy-Item $file "$stage/lib/gstreamer-1.0" } else { $missing += $plugin }
}
if ($missing) { throw "GStreamer has no plugin named $($missing -join ', ')" }
# TLS for https addresses.
Copy-Item "$gst/lib/gio/modules/gioopenssl.dll" "$stage/lib/gio/modules"

$vs = & "${env:ProgramFiles(x86)}/Microsoft Visual Studio/Installer/vswhere.exe" -latest -property installationPath
$dumpbin = Get-ChildItem "$vs/VC/Tools/MSVC/*/bin/Hostx64/x64/dumpbin.exe" | Select-Object -Last 1
$runtime = Get-ChildItem "$vs/VC/Redist/MSVC/*/x64/Microsoft.VC*.CRT" -Directory | Select-Object -Last 1

# Every library these files load, and what those load in turn. Names found in neither place
# belong to Windows.
$queue = [System.Collections.Queue]::new(@(Get-ChildItem $stage -Recurse -Include *.exe, *.dll | ForEach-Object FullName))
$seen = @{}
while ($queue.Count) {
    $dependents = & $dumpbin /nologo /dependents $queue.Dequeue()
    foreach ($line in $dependents) {
        if ($line -notmatch '^\s+(\S+\.dll)\s*$' -or $seen[$Matches[1]]) { continue }
        $name = $Matches[1]
        $seen[$name] = $true
        $source = @("$gst/bin/$name", "$runtime/$name") | Where-Object { Test-Path $_ } | Select-Object -First 1
        if ($source) {
            Copy-Item $source "$stage/bin"
            $queue.Enqueue((Resolve-Path "$stage/bin/$name").Path)
        }
    }
}
$gpl = Get-ChildItem $stage -Recurse -Include '*x264*', '*x265*', '*dvdread*', '*dvdnav*', '*a52*', '*mpeg2-*'
if ($gpl) { throw "Libraries under the GPL got in: $($gpl.Name -join ', ')" }

Copy-Item packaging/musubi.png, README.md, CHANGELOG.md, LICENSE $stage
# The program embeds these fonts and icons; their licences ask to ship the text along.
Copy-Item crates/musubi-gui/fonts/*-OFL.txt, crates/musubi-gui/icons/Lucide-LICENSE.txt "$stage/licenses"
Copy-Item packaging/GStreamer.txt "$stage/licenses"
if (Test-Path "$gst/share/licenses") { Copy-Item "$gst/share/licenses" "$stage/licenses/gstreamer" -Recurse }

# The licence as the setup shows it.
$text = (Get-Content LICENSE -Raw) -replace '([\\{}])', '\$1' -replace "`r?`n`r?`n", '\par\par ' -replace "`r?`n", ' '
[IO.File]::WriteAllText("$PWD/dist/license.rtf", "{\rtf1\ansi\deff0{\fonttbl{\f0 Segoe UI;}}\fs18 $text}")

$wix = "$env:WIX\bin"
function Invoke-Wix([string]$tool) {
    & "$wix\$tool.exe" @args -nologo
    if ($LASTEXITCODE) { throw "$tool failed" }
}
Invoke-Wix heat dir dist\stage -cg Files -dr INSTALLFOLDER -srd -sreg -scom -sfrag -ag -platform x64 -var var.Stage -out dist\files.wxs
function New-Setup([string]$number, [string]$file, [string]$compression) {
    Invoke-Wix candle -arch x64 -ext WixUtilExtension "-dVersion=$number" -dStage=dist\stage -out dist\ packaging\musubi.wxs dist\files.wxs
    # These checks ask every file in a user's profile for a registry value of its own, which only
    # matters when several users share one installation.
    Invoke-Wix light -ext WixUIExtension -ext WixUtilExtension "-cultures:en-us" -spdb "-dcl:$compression" `
        "-sice:ICE38" "-sice:ICE64" "-sice:ICE91" "-sice:ICE61" `
        -out $file dist\musubi.wixobj dist\files.wixobj
}
New-Setup $Version "dist\musubi-$Version-x86_64.msi" high
if ($WithNext) {
    $parts = $Version.Split('.')
    New-Setup "$($parts[0]).$($parts[1]).$([int]$parts[2] + 1)" dist\next\musubi.msi none
    $hash = (Get-FileHash dist/next/musubi.msi -Algorithm SHA256).Hash.ToLower()
    [IO.File]::WriteAllText("$PWD/dist/next/musubi.msi.sha256", "$hash  musubi.msi`n")
}
Remove-Item dist\*.wixobj, dist\files.wxs, dist\license.rtf

Copy-Item "dist/musubi-$Version-x86_64.msi" dist/musubi-x86_64.msi
foreach ($name in "musubi-$Version-x86_64.msi", 'musubi-x86_64.msi') {
    $hash = (Get-FileHash "dist/$name" -Algorithm SHA256).Hash.ToLower()
    [IO.File]::WriteAllText("$PWD/dist/$name.sha256", "$hash  $name`n")
}
[IO.File]::WriteAllText("$PWD/dist/notes.md", "$notes`n")
Get-ChildItem dist -File | Format-Table Name, Length

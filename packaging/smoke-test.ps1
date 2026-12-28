# Installs the setup from dist/ silently and tries the installed app the way a user has it:
# without the GStreamer installation the build used. Only for throwaway machines such as CI
# runners, because it uses the real profile and uninstalls Musubi at the end.
#
# Pictures and logs end up in smoke/.
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
Set-Location (Join-Path $PSScriptRoot '..')
Add-Type -AssemblyName System.Windows.Forms, System.Drawing

$out = New-Item -ItemType Directory -Force smoke
$setup = (Resolve-Path dist/musubi-x86_64-setup.exe).Path
$app = "$env:LOCALAPPDATA\Programs\Musubi"
$bin = "$app\bin"

function Assert($condition, [string]$what) {
    if (-not $condition) { throw "FAILED: $what" }
    Write-Host "ok: $what"
}

function Wait-Until([scriptblock]$condition, [int]$seconds = 30) {
    $end = (Get-Date).AddSeconds($seconds)
    while ((Get-Date) -lt $end) {
        if (& $condition) { return $true }
        Start-Sleep -Milliseconds 250
    }
    return $false
}

function Save-Screen([string]$name) {
    $bounds = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
    $picture = [System.Drawing.Bitmap]::new($bounds.Width, $bounds.Height)
    $canvas = [System.Drawing.Graphics]::FromImage($picture)
    $canvas.CopyFromScreen($bounds.Location, [System.Drawing.Point]::Empty, $bounds.Size)
    $picture.Save("$out\$name.png")
    $canvas.Dispose(); $picture.Dispose()
}

function Install([string[]]$extra) {
    $log = "$out\setup-$(Get-Date -Format HHmmss).log"
    $run = Start-Process $setup -Wait -PassThru -ArgumentList (
        @('/SP-', '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART', "/LOG=`"$log`"") + $extra)
    Assert ($run.ExitCode -eq 0) 'the setup succeeds'
}

function Get-Musubi { Get-Process musubi -ErrorAction SilentlyContinue }

# Programs the build needs, built while its GStreamer is still on the path.
$json = cargo test -p musubi-gui --lib --locked --no-run --message-format=json 2>$null
$media = $json | ForEach-Object { $_ | ConvertFrom-Json } |
    Where-Object { $_.reason -eq 'compiler-artifact' -and $_.profile.test -and $_.executable } |
    Select-Object -Last 1 -ExpandProperty executable
cargo build -p musubi --locked
cargo build -p musubi-core --example demo_backend --locked
Assert ($LASTEXITCODE -eq 0) 'the test programs build'

Install @()
Assert (Test-Path "$bin\musubi.exe") 'the program is installed'
Assert (Test-Path "$env:APPDATA\Microsoft\Windows\Start Menu\Programs\Musubi.lnk") 'the start menu has Musubi'
Assert (Test-Path 'HKCU:\Software\Classes\AppUserModelId\Koxility.Musubi') 'notifications have a name'

# From here on nothing of the build's GStreamer may help.
$env:PATH = ($env:PATH -split ';' | Where-Object { $_ -notlike '*gstreamer*' }) -join ';'
Get-ChildItem env: | Where-Object Name -like 'GST*' | ForEach-Object { Remove-Item "env:$($_.Name)" }
Rename-Item C:\gstreamer C:\gstreamer-away

try {
    Copy-Item $media "$bin\media-test.exe"
    $env:MUSUBI_TEST_HTTPS_VIDEO = "https://raw.githubusercontent.com/$env:GITHUB_REPOSITORY/$env:GITHUB_SHA/crates/musubi-gui/tests/media/h264-aac-ass.mkv"
    & "$bin\media-test.exe" plays_ --include-ignored --nocapture 2>&1 | Tee-Object "$out\media.log"
    Assert ($LASTEXITCODE -eq 0) 'the shipped libraries play videos'
    Remove-Item "$bin\media-test.exe"

    & "$bin\musubi-cli.exe" --version
    Assert ($LASTEXITCODE -eq 0) 'the command line starts'

    # The release build: one window, however often it is started.
    Start-Process "$bin\musubi.exe"
    Assert (Wait-Until { (Get-Musubi) -and (Get-Musubi).MainWindowHandle -ne 0 }) 'the app opens a window'
    Start-Sleep 5
    Save-Screen 'first-start'
    $first = (Get-Musubi).Id
    $second = Start-Process "$bin\musubi.exe" -PassThru
    Assert ($second.WaitForExit(15000)) 'a second start ends'
    Assert ((Get-Musubi).Id -eq $first) 'the first copy stays'

    # An update while the app runs, as the app itself does it.
    Install @("/RELAUNCH=`"$bin\musubi.exe`"", '/TRAY=1')
    Assert (Wait-Until { (Get-Musubi) -and (Get-Musubi).Id -ne $first }) 'the update starts the new version'
    Start-Sleep 5
    Assert ((Get-Musubi).MainWindowHandle -eq 0) 'the new version starts in the tray'
    Start-Process "$bin\musubi.exe"
    Assert (Wait-Until { (Get-Musubi | Where-Object MainWindowHandle -ne 0) }) 'a later start brings the window back'
    & "$bin\musubi-cli.exe" quit
    Assert ($LASTEXITCODE -eq 0 -and (Wait-Until { -not (Get-Musubi) } 10)) 'the command line ends the app'

    # The debug build talks to the demo servers, with the libraries of the setup.
    Copy-Item target\debug\musubi.exe "$bin\musubi-demo.exe"
    $video = (Resolve-Path crates\musubi-gui\tests\media\h264-aac-ass.mkv).Path
    $demo = Start-Process target\debug\examples\demo_backend.exe -PassThru -ArgumentList '--login', "`"$video`"" `
        -RedirectStandardOutput "$out\demo.log" -RedirectStandardError "$out\demo-errors.log"
    Assert (Wait-Until { (Get-Content "$out\demo.log" -Raw) -match 'LOGGED_IN=1' }) 'the demo servers run'
    $env:MUSUBI_DEV_ANILIST_ENDPOINT = [regex]::Match((Get-Content "$out\demo.log" -Raw), 'ANILIST=(\S+)').Groups[1].Value
    $window = Start-Process "$bin\musubi-demo.exe" -PassThru
    Start-Sleep 15
    Save-Screen 'demo-home'
    foreach ($page in @(2, 3, 6, 8)) {
        [System.Windows.Forms.SendKeys]::SendWait("^$page")
        Start-Sleep 4
        Save-Screen "demo-page-$page"
    }
    Assert (-not $window.HasExited) 'the app runs with content'
    Stop-Process $window, $demo
    $window.WaitForExit()
    Remove-Item "$bin\musubi-demo.exe"

    $log = Get-ChildItem "$env:LOCALAPPDATA\musubi\state" -Filter 'musubi.log*' | Get-Content
    $log | Set-Content "$out\musubi.log"
    Assert (-not ($log -match 'GStreamer')) 'the log has no complaint about GStreamer'

    $uninstall = Start-Process "$app\unins000.exe" -Wait -PassThru -ArgumentList '/VERYSILENT', '/SUPPRESSMSGBOXES'
    Assert ($uninstall.ExitCode -eq 0) 'uninstalling succeeds'
    Assert (Wait-Until { -not (Test-Path "$bin\musubi.exe") }) 'the program is gone'
    Assert (Test-Path "$env:APPDATA\musubi\config\config.toml") 'the settings stay'
}
finally {
    Save-Screen 'last'
    Get-ChildItem "$env:LOCALAPPDATA\musubi\state" -Filter 'musubi.log*' -ErrorAction SilentlyContinue |
        Get-Content | Set-Content "$out\musubi.log"
    Get-Process musubi, musubi-demo, demo_backend -ErrorAction SilentlyContinue | Stop-Process -Force
    Rename-Item C:\gstreamer-away C:\gstreamer
}

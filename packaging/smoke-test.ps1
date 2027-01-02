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
$setup = (Resolve-Path dist/musubi-x86_64.msi).Path
$next = (Resolve-Path dist/next/musubi.msi).Path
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

Add-Type -Namespace Smoke -Name Mouse -MemberDefinition @'
[DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
[DllImport("user32.dll")] public static extern void mouse_event(uint flags, int x, int y, uint data, System.UIntPtr extra);
'@
function Send-Click([int]$x, [int]$y) {
    [Smoke.Mouse]::SetCursorPos($x, $y) | Out-Null
    Start-Sleep -Milliseconds 200
    [Smoke.Mouse]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero)
    [Smoke.Mouse]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero)
}

function Invoke-Msi([string]$what, [string[]]$arguments) {
    $log = "$out\$($what -replace ' ', '-').log"
    $run = Start-Process msiexec -Wait -PassThru -ArgumentList ($arguments + @('/qn', '/norestart', '/l*v', "`"$log`""))
    Assert ($run.ExitCode -eq 0) "$what succeeds"
}

# What Windows Installer knows by the name of Musubi: the version of each entry.
function Get-Installed {
    $installer = New-Object -ComObject WindowsInstaller.Installer
    # By name, because PowerShell sees no members on this object.
    $read = { param($name, $arguments) $installer.GetType().InvokeMember($name, 'GetProperty', $null, $installer, $arguments) }
    foreach ($code in @(& $read 'Products' $null)) {
        if ((& $read 'ProductInfo' @($code, 'InstalledProductName')) -eq 'Musubi') {
            & $read 'ProductInfo' @($code, 'VersionString')
        }
    }
}

# The entries under Settings > Apps.
function Get-Listed {
    'HKCU:', 'HKLM:' | ForEach-Object { Get-ChildItem "$_\Software\Microsoft\Windows\CurrentVersion\Uninstall" -ErrorAction SilentlyContinue } |
        Where-Object { $_.GetValue('DisplayName') -eq 'Musubi' }
}

function Get-Musubi { Get-Process musubi -ErrorAction SilentlyContinue }

# By its title, because the toolkit always has a helper window that nobody sees.
function Test-Window { [bool](Get-Musubi | Where-Object MainWindowTitle -eq 'Musubi') }

# Programs the build needs, built while its GStreamer is still on the path.
function Get-TestProgram([string[]]$target) {
    cargo test @target --locked --no-run --message-format=json 2>$null | ForEach-Object { $_ | ConvertFrom-Json } |
        Where-Object { $_.reason -eq 'compiler-artifact' -and $_.profile.test -and $_.executable } |
        Select-Object -Last 1 -ExpandProperty executable
}
$media = Get-TestProgram '-p', 'musubi-gui', '--lib'
$update = Get-TestProgram '-p', 'musubi-core', '--test', 'e2e'
cargo build -p musubi --locked
cargo build -p musubi-core --example demo_backend --locked
Assert ($LASTEXITCODE -eq 0) 'the test programs build'

Invoke-Msi 'installing' @('/i', "`"$setup`"")
Assert (Test-Path "$bin\musubi.exe") 'the program is installed'
$before = Get-Installed
Get-Listed | ForEach-Object { Write-Host "listed at $($_.Name)" }
Assert (@(Get-Listed).Count -eq 1) 'Windows lists it among the apps'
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
    Assert (Wait-Until { Test-Window }) 'the app opens a window'
    Start-Sleep 5
    Save-Screen 'first-start'
    $first = (Get-Musubi).Id
    $second = Start-Process "$bin\musubi.exe" -PassThru
    Assert ($second.WaitForExit(15000)) 'a second start ends'
    Assert ((Get-Musubi).Id -eq $first) 'the first copy stays'

    # The update as the app does it, with a stand-in for GitHub: download, check, hand over.
    # The first copy still runs, so the setup has to close it.
    $env:MUSUBI_TEST_SETUP = $next
    Copy-Item $update "$bin\update-test.exe"
    $updater = Start-Process "$bin\update-test.exe" -PassThru -NoNewWindow -ArgumentList 'updates_itself', '--ignored', '--nocapture'
    Assert ($updater.WaitForExit(120000)) 'the update is downloaded and checked'
    # Asked once per round: the old process can end between two questions.
    Assert (Wait-Until { $now = Get-Musubi; $now -and $now.Id -ne $first } 180) 'the update starts the new version'
    Start-Sleep 5
    Assert (-not (Test-Window)) 'the new version starts in the tray'
    $versions = @(Get-Installed)
    Assert ($versions.Count -eq 1 -and $versions[0] -ne $before -and @(Get-Listed).Count -eq 1) 'Windows lists only the new version'
    Assert ((Get-ChildItem "$app\lib\gstreamer-1.0").Count -gt 30) 'all plugins are there after the update'
    Remove-Item "$bin\update-test.exe"
    Start-Process "$bin\musubi.exe"
    Assert (Wait-Until { Test-Window }) 'a later start brings the window back'
    & "$bin\musubi-cli.exe" quit
    Assert ($LASTEXITCODE -eq 0 -and (Wait-Until { -not (Get-Musubi) } 10)) 'the command line ends the app'

    # Room for the whole window in the pictures.
    powershell.exe -NoProfile -Command 'Set-DisplayResolution -Width 1920 -Height 1080 -Force' | Out-Null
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
    # "Watch Now" on Home. The pictures show whether the video appears in the window.
    [System.Windows.Forms.SendKeys]::SendWait('^1')
    Start-Sleep 2
    Send-Click 410 879
    foreach ($shot in 1..3) { Start-Sleep -Milliseconds 900; Save-Screen "demo-playing-$shot" }
    Assert (-not $window.HasExited) 'the app runs with content and plays a video'
    Stop-Process $window, $demo
    $window.WaitForExit()
    Remove-Item "$bin\musubi-demo.exe"

    $log = Get-ChildItem "$env:LOCALAPPDATA\musubi\logs" -Filter 'musubi.log*' | Get-Content
    $log | Set-Content "$out\musubi.log"
    Assert (-not ($log -match 'GStreamer')) 'the log has no complaint about GStreamer'

    # Uninstalling closes the app as well and leaves nothing behind but the user's own files.
    $run = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
    Set-ItemProperty $run Musubi "`"$bin\musubi.exe`" gui --hidden"
    Start-Process "$bin\musubi.exe"
    Assert (Wait-Until { Get-Musubi }) 'the app runs once more'
    Start-Sleep 5
    Invoke-Msi 'uninstalling' @('/x', "`"$next`"")
    Assert (-not (Get-Musubi)) 'uninstalling closed the app'
    Assert (-not (Get-ItemProperty $run).PSObject.Properties['Musubi']) 'the autostart entry is gone'
    Assert (-not (Get-Installed) -and -not (Get-Listed)) 'Windows no longer lists it'
    Assert (-not (Test-Path 'HKCU:\Software\Musubi')) 'the registry is clean'
    Assert (-not (Test-Path "$env:APPDATA\Microsoft\Windows\Start Menu\Programs\Musubi.lnk")) 'the start menu entry is gone'
    Assert (Wait-Until { -not (Test-Path "$bin\musubi.exe") }) 'the program is gone'
    Assert (Test-Path "$env:APPDATA\musubi\config\config.toml") 'the settings stay'

    # Everything above ran as an administrator. Someone who is none has to manage as well.
    $password = [guid]::NewGuid().ToString('N').Substring(0, 10) + 'aA1!'
    net user musubi-guest $password /add | Out-Null
    $shared = New-Item -ItemType Directory -Force C:\Users\Public\musubi-smoke
    Copy-Item $setup "$shared\musubi.msi"
    $guest = [pscredential]::new('musubi-guest', (ConvertTo-SecureString $password -AsPlainText -Force))
    icacls $shared /grant 'musubi-guest:(OI)(CI)M' | Out-Null
    # Windows Server keeps such users from any MSI (error 1625). Windows 10 and 11 do not.
    $policy = 'HKLM:\Software\Policies\Microsoft\Windows\Installer'
    New-Item $policy -Force | Out-Null
    Set-ItemProperty $policy DisableMSI 0 -Type DWord
    $run = Start-Process msiexec -Credential $guest -LoadUserProfile -WorkingDirectory $shared -Wait -PassThru `
        -ArgumentList '/i', "$shared\musubi.msi", '/qn', '/norestart', '/l*v', "$shared\guest.log"
    Copy-Item "$shared\guest.log" $out -ErrorAction SilentlyContinue
    $installed = Test-Path C:\Users\musubi-guest*\AppData\Local\Programs\Musubi\bin\musubi.exe
    if ($run.ExitCode -or -not $installed) {
        Write-Host "msiexec ended with $($run.ExitCode)"
        Get-Content "$shared\guest.log" -ErrorAction SilentlyContinue |
            Select-String 'error|return value 3|ALLUSERS|MSIINSTALLPERUSER|privileged|LocalAppDataFolder|INSTALLFOLDER' | Select-Object -Last 40 | Out-Host
    }
    Assert ($run.ExitCode -eq 0 -and $installed) 'someone without administrator rights can install it'
}
finally {
    Save-Screen 'last'
    Get-ChildItem "$env:LOCALAPPDATA\musubi\logs" -Filter 'musubi.log*' -ErrorAction SilentlyContinue |
        Get-Content | Set-Content "$out\musubi.log"
    Get-Process musubi, musubi-demo, demo_backend -ErrorAction SilentlyContinue | Stop-Process -Force
    Rename-Item C:\gstreamer-away C:\gstreamer
}

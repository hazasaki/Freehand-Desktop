param([string]$Binary = "$PSScriptRoot\target\release\freehand-desktop.exe")
$ErrorActionPreference = 'Stop'
$homeDir = Join-Path $env:LOCALAPPDATA 'Programs\Freehand Desktop'
$exe = Join-Path $homeDir 'freehand-desktop.exe'
$links = @([Environment]::GetFolderPath('DesktopDirectory'), [Environment]::GetFolderPath('Programs'))
if (!(Test-Path -LiteralPath $Binary -PathType Leaf)) { throw 'Build the Windows release binary first.' }
$shell = New-Object -ComObject WScript.Shell
foreach ($dir in $links) {
    $target = Join-Path $dir 'Freehand Desktop.lnk'
    if ((Test-Path -LiteralPath $target) -and $shell.CreateShortcut($target).TargetPath -ne $exe) {
        throw "Another app owns $target"
    }
}
New-Item -ItemType Directory -Path $homeDir -Force | Out-Null
if (Test-Path -LiteralPath $exe) {
    if (Get-Process -Name freehand-desktop -ErrorAction Ignore | Where-Object Path -eq $exe) {throw 'Close Freehand Desktop before updating.'}
    Copy-Item -LiteralPath $exe -Destination "$exe.old" -Force
}
Copy-Item -LiteralPath $Binary -Destination $exe -Force
if ((Get-FileHash $Binary).Hash -ne (Get-FileHash $exe).Hash) { throw 'Installed file differs from build.' }
$appId = 'HKCU:\Software\Classes\AppUserModelId\Freehand.Desktop'
Copy-Item -LiteralPath "$PSScriptRoot\assets\favicon.png" -Destination "$homeDir\freehand.png" -Force
New-Item -Path $appId -Force | Out-Null
Set-ItemProperty $appId DisplayName 'Freehand Desktop'
Set-ItemProperty $appId IconUri "$homeDir\freehand.png"
foreach ($dir in $links) {
    $target = Join-Path $dir 'Freehand Desktop.lnk'
    $shortcut = $shell.CreateShortcut($target)
    $shortcut.TargetPath = $exe
    $shortcut.WorkingDirectory = $homeDir
    $shortcut.IconLocation = "$exe,0"
    $shortcut.Description = 'Freehand Desktop - Ubuntu / WSL'
    $shortcut.Save()
    if ($shell.CreateShortcut($target).TargetPath -ne $exe) {throw 'Bad shortcut'}
    Write-Host "Shortcut: $target"
}
Write-Host "SHA256 verified: $exe"

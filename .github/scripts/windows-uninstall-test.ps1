# Uninstalls Flowbit and checks that it cleans up what it registered in Windows, but
# leaves alone what belongs to another program. For GitHub's machines.
# Usage: windows-uninstall-test.ps1 <installer> <install folder>
param(
  [Parameter(Mandatory)][string]$Setup,
  [Parameter(Mandatory)][string]$Folder
)
$ErrorActionPreference = 'Stop'
$classes = 'HKCU:\Software\Classes'

# The same keys as src-tauri/src/handlers.rs
function Register([string]$Magnet) {
  foreach ($key in 'magnet\shell\open\command', 'Flowbit.torrent\shell\open\command', '.torrent\OpenWithProgids') {
    New-Item -Force "$classes\$key" | Out-Null
  }
  Set-Item "$classes\magnet\shell\open\command" "`"$Magnet`" `"%1`""
  Set-Item "$classes\Flowbit.torrent\shell\open\command" "`"$Folder\Flowbit.exe`" `"%1`""
  Set-Item "$classes\.torrent" 'Flowbit.torrent'
  Set-ItemProperty "$classes\.torrent\OpenWithProgids" 'Flowbit.torrent' ''
}

function Uninstall {
  $run = Start-Process "$Folder\uninstall.exe" /S -Wait -PassThru
  if ($run.ExitCode) { throw "The uninstaller failed: $($run.ExitCode)" }
  # It continues as a copy of itself, so the first one ends early
  foreach ($i in 1..60) { if (-not (Test-Path "$Folder\Flowbit.exe")) { break }; Start-Sleep 1 }
  Start-Sleep 3
  if (Test-Path "$Folder\Flowbit.exe") { throw 'Flowbit is still there' }
}

function CheckTorrentFiles {
  if (Test-Path "$classes\Flowbit.torrent") { throw 'The .torrent type is still there' }
  if ((Get-Item "$classes\.torrent").GetValue('')) { throw '.torrent files still open with Flowbit' }
}

Register "$Folder\Flowbit.exe"
Uninstall
if (Test-Path "$classes\magnet") { throw 'Magnet links still open with Flowbit' }
CheckTorrentFiles

# Again, with magnet links taken over by another program
$install = Start-Process $Setup /S -Wait -PassThru
if ($install.ExitCode) { throw "The installer failed: $($install.ExitCode)" }
Register 'C:\Other\other.exe'
Uninstall
if (-not (Test-Path "$classes\magnet")) { throw "Another program's magnet links were removed" }
CheckTorrentFiles
'Uninstalling cleans up fine'

# Starts Flowbit and checks that it keeps running, that the torrent engine and the
# streaming server are up, that it uses the data folder it should, and that the mpv next
# to it runs. For GitHub's machines: it starts the real app, not a test copy.
# Usage: windows-smoke-test.ps1 <path to Flowbit.exe> <data folder>
param(
  [Parameter(Mandatory)][string]$App,
  [Parameter(Mandatory)][string]$Data
)
$ErrorActionPreference = 'Stop'

$mpv = Start-Process "$(Split-Path $App)\resources\mpv\mpv.exe" '--version' -PassThru
if (-not $mpv.WaitForExit(30000)) { $mpv.Kill(); throw 'mpv did not answer' }
if ($mpv.ExitCode) { throw "mpv failed: $($mpv.ExitCode)" }

$flowbit = Start-Process $App -PassThru
try {
  $listening = $false
  foreach ($i in 1..60) {
    Start-Sleep 1
    if ($flowbit.HasExited) { throw "Flowbit stopped: $($flowbit.ExitCode)" }
    $listening = [bool](Get-NetTCPConnection -State Listen -LocalPort 52525 -ErrorAction Ignore |
      Where-Object OwningProcess -EQ $flowbit.Id)
    if ($listening) { break }
  }
  if (-not $listening) { throw 'The streaming server is not listening' }
  Start-Sleep 5
  if ($flowbit.HasExited) { throw "Flowbit stopped: $($flowbit.ExitCode)" }
  if (-not (Test-Path "$Data\session")) { throw "The torrent engine did not start in $Data" }
  "Flowbit started fine: $App"
} finally {
  if (-not $flowbit.HasExited) { $flowbit.Kill($true); $flowbit.WaitForExit() }
}

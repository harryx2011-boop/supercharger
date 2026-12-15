# Installs a Supercharger NSIS build silently. Run elevated (it asks for UAC itself when not).
# Other Claude sessions keep bin\supercharge-mcp.exe open, which blocks the installer from
# replacing it; a running exe can still be renamed, so it is moved aside first.
# Log: %TEMP%\supercharger-install.log
param([Parameter(Mandatory = $true)][string]$Installer)

$Installer = (Resolve-Path -LiteralPath $Installer -ErrorAction Stop).Path
$log = Join-Path $env:TEMP 'supercharger-install.log'
$admin = ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
if (-not $admin) {
  $p = Start-Process powershell -Verb RunAs -Wait -PassThru -ArgumentList @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', "`"$PSCommandPath`"", '-Installer', "`"$Installer`"")
  Get-Content $log -ErrorAction SilentlyContinue
  exit $p.ExitCode
}

Start-Transcript -Path $log -Force | Out-Null
try {
  if (-not (Test-Path $Installer)) { throw "installer not found: $Installer" }
  $bin = 'C:\Program Files\Supercharger\bin'
  $mcp = Join-Path $bin 'supercharge-mcp.exe'
  if (Test-Path $mcp) {
    $old = (Get-Item $mcp).VersionInfo.ProductVersion
    $aside = Join-Path $bin ("supercharge-mcp.pre-{0}-{1}.exe" -f $old, (Get-Date -Format 'HHmmss'))
    Rename-Item $mcp $aside
    "moved aside: $aside"
  }
  $r = Start-Process $Installer -ArgumentList '/S' -Wait -PassThru
  "installer exit code: $($r.ExitCode)"
  if ($r.ExitCode -ne 0 -and $aside -and -not (Test-Path $mcp)) {
    Rename-Item $aside $mcp
    "install failed: put supercharge-mcp.exe back"
  }
  $app = 'C:\Program Files\Supercharger\supercharge-app.exe'
  "installed app version: $((Get-Item $app).VersionInfo.ProductVersion)"
  exit $r.ExitCode
} catch {
  "failed: $_"
  exit 1
} finally {
  Stop-Transcript | Out-Null
}

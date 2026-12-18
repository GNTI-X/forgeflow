$ErrorActionPreference = "Stop"

$Repo = if ($env:FORGEFLOW_REPO) { $env:FORGEFLOW_REPO } else { "GNTI-X/forgeflow" }
$InstallDir = Join-Path $HOME ".local\bin"
New-Item -ItemType Directory -Force -Path $InstallDir | Out-Null

$Url = "https://github.com/$Repo/releases/latest/download/forgeflow-x86_64-pc-windows-msvc.exe"
$Dest = Join-Path $InstallDir "forgeflow.exe"

Write-Host "Installing forgeflow to $Dest..."
Invoke-WebRequest -Uri $Url -OutFile $Dest
Write-Host "✓ Installed forgeflow. Add $InstallDir to your PATH and run 'forgeflow init'."

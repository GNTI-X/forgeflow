$ErrorActionPreference = "Stop"

$Repo = if ($env:FORGEFLOW_REPO) { $env:FORGEFLOW_REPO } else { "GNTI-X/forgeflow" }
$InstallDir = if ($env:FORGEFLOW_INSTALL_DIR) { $env:FORGEFLOW_INSTALL_DIR } else { Join-Path $HOME ".local\bin" }
$Version = if ($env:FORGEFLOW_VERSION) { $env:FORGEFLOW_VERSION } else { "latest" }

if ($Version -eq "latest") {
    $BaseUrl = "https://github.com/$Repo/releases/latest/download"
} else {
    if (-not $Version.StartsWith("v")) { $Version = "v$Version" }
    $BaseUrl = "https://github.com/$Repo/releases/download/$Version"
}

$Asset = "forgeflow-x86_64-pc-windows-msvc.exe"
$Url = "$BaseUrl/$Asset"
$Dest = Join-Path $InstallDir "forgeflow.exe"

New-Item -ItemType Directory -Force -Path $InstallDir | Out-Null

Write-Host "Installing forgeflow $Version to $Dest..."
Invoke-WebRequest -Uri $Url -OutFile $Dest

# Verify SHA256 when the release publishes checksums.
$Expected = $null
try {
    $Sums = (Invoke-WebRequest -Uri "$BaseUrl/SHA256SUMS" -UseBasicParsing).Content
    foreach ($Line in ($Sums -split "`n")) {
        $Parts = ($Line.Trim() -split "\s+")
        if ($Parts.Length -ge 2 -and $Parts[1].TrimStart("*") -eq $Asset) {
            $Expected = $Parts[0].ToLower()
            break
        }
    }
} catch {
    Write-Warning "SHA256SUMS not available for $Version; skipping checksum verification."
}

if ($Expected) {
    $Actual = (Get-FileHash $Dest -Algorithm SHA256).Hash.ToLower()
    if ($Actual -ne $Expected) {
        Remove-Item $Dest -Force
        throw "Checksum mismatch for $Asset (expected $Expected, got $Actual)"
    }
    Write-Host "✓ Verified SHA256 checksum"
}

Write-Host "✓ Installed forgeflow. Add $InstallDir to your PATH and run 'forgeflow init'."

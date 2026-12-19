param(
    [switch]$Onnx,
    [switch]$Desktop
)

$ErrorActionPreference = "Stop"
$ProgressPreference = "SilentlyContinue"
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12

$Repo = if ($env:FORGEFLOW_REPO) { $env:FORGEFLOW_REPO } else { "GNTI-X/forgeflow" }
$InstallDir = if ($env:FORGEFLOW_INSTALL_DIR) { $env:FORGEFLOW_INSTALL_DIR } else { Join-Path $HOME ".local\bin" }
$Version = if ($env:FORGEFLOW_VERSION) { $env:FORGEFLOW_VERSION } else { "latest" }

function Test-Truthy([string]$Value) {
    return @("1", "true", "yes", "on") -contains $Value.ToLowerInvariant()
}

# `-Onnx` / `-Desktop` switches work when running install.ps1 directly; env vars also
# work with the piped `irm ... | iex` form (which cannot pass script parameters).
if ($env:FORGEFLOW_ONNX -and (Test-Truthy $env:FORGEFLOW_ONNX)) { $Onnx = $true }
if ($env:FORGEFLOW_DESKTOP -and (Test-Truthy $env:FORGEFLOW_DESKTOP)) { $Desktop = $true }

if ($Onnx -and $Desktop) {
    throw "FORGEFLOW_ONNX and FORGEFLOW_DESKTOP select different binaries; set only one."
}

if ($Version -eq "latest") {
    $BaseUrl = "https://github.com/$Repo/releases/latest/download"
} else {
    if (-not $Version.StartsWith("v")) { $Version = "v$Version" }
    $BaseUrl = "https://github.com/$Repo/releases/download/$Version"
}

if ($Desktop) {
    $Asset = "forgeflow-desktop-x86_64-pc-windows-msvc.exe"
    $DestName = "forgeflow-desktop.exe"
} elseif ($Onnx) {
    $Asset = "forgeflow-onnx-x86_64-pc-windows-msvc.exe"
    $DestName = "forgeflow.exe"
} else {
    $Asset = "forgeflow-x86_64-pc-windows-msvc.exe"
    $DestName = "forgeflow.exe"
}

$Url = "$BaseUrl/$Asset"
$Dest = Join-Path $InstallDir $DestName

New-Item -ItemType Directory -Force -Path $InstallDir | Out-Null

function Get-ExpectedSha256([string]$SumsText, [string]$AssetName) {
    if (-not $SumsText) { return $null }
    foreach ($Line in ($SumsText -split "`n")) {
        $Parts = ($Line.Trim() -split "\s+")
        if ($Parts.Length -ge 2 -and $Parts[1].TrimStart("*") -eq $AssetName) {
            return $Parts[0].ToLowerInvariant()
        }
    }
    return $null
}

function Install-VerifiedFile(
    [string]$AssetUrl,
    [string]$AssetName,
    [string]$Destination,
    [string]$SumsText,
    [bool]$SumsAvailable
) {
    $DownloadTmp = "$Destination.download"
    Invoke-WebRequest -Uri $AssetUrl -OutFile $DownloadTmp -UseBasicParsing
    try {
        if ($SumsAvailable) {
            $Expected = Get-ExpectedSha256 $SumsText $AssetName
            if ($Expected) {
                $Actual = (Get-FileHash $DownloadTmp -Algorithm SHA256).Hash.ToLowerInvariant()
                if ($Actual -ne $Expected) {
                    throw "Checksum mismatch for $AssetName (expected $Expected, got $Actual)"
                }
                Write-Host "✓ Verified SHA256 checksum for $AssetName"
            } else {
                Write-Warning "SHA256SUMS has no entry for $AssetName; skipping checksum verification."
            }
        } else {
            Write-Warning "SHA256SUMS not available for $Version; skipping checksum verification of $AssetName."
        }
        Move-Item -Force -Path $DownloadTmp -Destination $Destination
    } catch {
        Remove-Item $DownloadTmp -Force -ErrorAction SilentlyContinue
        throw
    }
}

# Verify SHA256 when the release publishes checksums.
$Sums = $null
$SumsAvailable = $false
try {
    $Sums = (Invoke-WebRequest -Uri "$BaseUrl/SHA256SUMS" -UseBasicParsing).Content
    if ($Sums -is [byte[]]) { $Sums = [System.Text.Encoding]::UTF8.GetString($Sums) }
    $SumsAvailable = $true
} catch {
    Write-Warning "SHA256SUMS not available for $Version; skipping checksum verification."
}

Write-Host "Installing $DestName $Version ($Asset) to $Dest..."
Install-VerifiedFile -AssetUrl $Url -AssetName $Asset -Destination $Dest -SumsText $Sums -SumsAvailable $SumsAvailable

if ($Desktop) {
    Write-Host "✓ Installed forgeflow-desktop. Add $InstallDir to your PATH and run 'forgeflow-desktop'."
} elseif ($Onnx) {
    # The ONNX build imports DirectML.dll at load time; it must sit next to forgeflow.exe.
    $DllAsset = "forgeflow-onnx-x86_64-pc-windows-msvc-directml.dll"
    $DllDest = Join-Path $InstallDir "DirectML.dll"
    Write-Host "Installing DirectML runtime ($DllAsset) to $DllDest..."
    Install-VerifiedFile -AssetUrl "$BaseUrl/$DllAsset" -AssetName $DllAsset -Destination $DllDest -SumsText $Sums -SumsAvailable $SumsAvailable
    Write-Host "✓ Installed the ONNX-enabled forgeflow + DirectML runtime. Add $InstallDir to your PATH and run 'forgeflow init --indexer text-only'."
} else {
    Write-Host "✓ Installed forgeflow. Add $InstallDir to your PATH and run 'forgeflow init'."
}

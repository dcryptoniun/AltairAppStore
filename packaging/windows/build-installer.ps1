<#
.SYNOPSIS
    Packages Altair App Store release artifacts locally (Setup Installer EXE, Portable ZIP, SHA256SUMS).
#>
param(
    [switch]$SkipBuild,
    [string]$OutputDir = "dist"
)

$ErrorActionPreference = "Stop"
$RepoRoot = Resolve-Path (Join-Path $PSScriptRoot "..\..")
Push-Location $RepoRoot

try {
    $cargoText = Get-Content "Cargo.toml" -Raw
    if ($cargoText -notmatch '(?ms)\[workspace\.package\].*?^version\s*=\s*"([^"]+)"') {
        throw "Could not extract [workspace.package].version from Cargo.toml"
    }
    $Version = $Matches[1].Trim()
    $NumericVersion = ($Version -split '[-+]')[0]
    $Tag = "v$Version"

    if (-not $SkipBuild) {
        Write-Host "Building release binary (cargo build --release -p altair-app)..." -ForegroundColor Cyan
        cargo build --release -p altair-app
        if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
    }

    $ExePath = Join-Path $RepoRoot "target\release\altair.exe"
    if (-not (Test-Path $ExePath)) {
        throw "Release binary not found at $ExePath"
    }
    $CliExePath = Join-Path $RepoRoot "target\release\altair-cli.exe"
    if (-not (Test-Path $CliExePath)) {
        throw "Release CLI binary not found at $CliExePath"
    }
    $ElevatorExePath = Join-Path $RepoRoot "target\release\altair-elevator.exe"
    if (-not (Test-Path $ElevatorExePath)) {
        throw "Release Elevator binary not found at $ElevatorExePath"
    }

    $DistAbs = Join-Path $RepoRoot $OutputDir
    $StageDir = Join-Path $DistAbs "altair-portable-win64"
    New-Item -ItemType Directory -Force -Path $DistAbs | Out-Null
    New-Item -ItemType Directory -Force -Path $StageDir | Out-Null

    $PortableName = "altair-$Tag-windows-x64-portable.zip"
    $SetupBaseName = "altair-$Tag-windows-x64-setup"
    $SetupName = "$SetupBaseName.exe"

    Copy-Item $ExePath (Join-Path $StageDir "altair.exe") -Force
    Copy-Item $CliExePath (Join-Path $StageDir "altair.com") -Force
    Copy-Item $ElevatorExePath (Join-Path $StageDir "altair-elevator.exe") -Force
    New-Item -ItemType File -Force -Path (Join-Path $StageDir "altair.portable") | Out-Null
    Copy-Item "LICENSE-MIT" (Join-Path $StageDir "LICENSE-MIT") -Force
    Copy-Item "LICENSE-APACHE" (Join-Path $StageDir "LICENSE-APACHE") -Force
    Copy-Item "README.md" (Join-Path $StageDir "README.md") -Force

    Compress-Archive -Path (Join-Path $StageDir "*") -DestinationPath (Join-Path $DistAbs $PortableName) -Force

    $IsccCmd = Get-Command "ISCC.exe" -ErrorAction SilentlyContinue | Select-Object -ExpandProperty Source
    if (-not $IsccCmd) {
        $Candidates = @(
            "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe",
            "$env:ProgramFiles\Inno Setup 6\ISCC.exe",
            "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe"
        )
        $IsccCmd = $Candidates | Where-Object { Test-Path $_ } | Select-Object -First 1
    }

    if (-not $IsccCmd) {
        throw "Inno Setup 6 (ISCC.exe) not found. Install via: winget install JRSoftware.InnoSetup (or choco install innosetup)"
    }

    Write-Host "Compiling Windows Setup Installer with $IsccCmd..." -ForegroundColor Cyan
    $IssPath = Join-Path $RepoRoot "packaging\windows\altair-setup.iss"
    & $IsccCmd `
        "/DAppVersion=$Version" `
        "/DNumericVersion=$NumericVersion" `
        "/DSourceExe=$ExePath" `
        "/DCliSourceExe=$CliExePath" `
        "/DElevatorSourceExe=$ElevatorExePath" `
        "/DOutputDir=$DistAbs" `
        "/DOutputBaseFilename=$SetupBaseName" `
        $IssPath
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

    $Hashes = @(
        "$((Get-FileHash (Join-Path $DistAbs $SetupName) -Algorithm SHA256).Hash.ToLower())  $SetupName"
        "$((Get-FileHash (Join-Path $DistAbs $PortableName) -Algorithm SHA256).Hash.ToLower())  $PortableName"
    )
    $Hashes | Out-File -Encoding ascii (Join-Path $DistAbs "SHA256SUMS.txt")

    Write-Host "Created artifacts in ${DistAbs}:" -ForegroundColor Green
    Write-Host "  - $SetupName"
    Write-Host "  - $PortableName"
    Write-Host "  - SHA256SUMS.txt"
}
finally {
    Pop-Location
}

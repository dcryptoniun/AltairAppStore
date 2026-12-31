<#
.SYNOPSIS
    Packages Altair App Store release artifacts locally (Setup Installer EXE, Portable ZIP, SHA256SUMS).
#>
param(
    [switch]$SkipBuild,
    [string]$OutputDir = "dist",
    [switch]$RequireInno7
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
        Write-Host "Building release binaries (cargo build --release --locked -p altair-cli -p altair-app)..." -ForegroundColor Cyan
        cargo build --release --locked -p altair-cli -p altair-app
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

    $DistAbs = if ([System.IO.Path]::IsPathRooted($OutputDir)) {
        $OutputDir
    } else {
        Join-Path $RepoRoot $OutputDir
    }
    $StageDir = Join-Path $DistAbs "altair-portable-win64"
    New-Item -ItemType Directory -Force -Path $DistAbs | Out-Null
    if (Test-Path $StageDir) {
        Remove-Item -Path $StageDir -Recurse -Force -ErrorAction Stop
    }
    New-Item -ItemType Directory -Force -Path $StageDir -ErrorAction Stop | Out-Null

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

    function Get-InnoDetectedMajorAndLabel([string]$isccPath) {
        $dir = Split-Path $isccPath -Parent
        $hasX64Stub = Test-Path (Join-Path $dir "Setup.e64")
        $unins = Join-Path $dir "unins000.exe"
        $uninsVer = if (Test-Path $unins) {
            (Get-Item $unins).VersionInfo.ProductVersion.Trim()
        } else {
            ""
        }
        $isInno7 = $uninsVer.StartsWith("7.") -or $hasX64Stub
        $label = if ($uninsVer) {
            "v$uninsVer"
        } elseif ($isInno7) {
            "Inno Setup 7"
        } else {
            "Inno Setup 6"
        }
        return @{ IsInno7 = $isInno7; Label = $label }
    }

    $Inno7Candidates = @(
        $env:ALTAIR_ISCC_PATH,
        "$env:ProgramFiles\Inno Setup 7\ISCC.exe",
        "$env:LOCALAPPDATA\Programs\Inno Setup 7\ISCC.exe",
        "${env:ProgramFiles(x86)}\Inno Setup 7\ISCC.exe"
    ) | Where-Object { $_ -and (Test-Path $_) }
    $IsccCmd = $Inno7Candidates | Select-Object -First 1

    if (-not $IsccCmd) {
        $PathIscc = Get-Command "ISCC.exe" -ErrorAction SilentlyContinue | Select-Object -ExpandProperty Source
        if ($PathIscc) {
            $pathInfo = Get-InnoDetectedMajorAndLabel $PathIscc
            if (-not $RequireInno7 -or $pathInfo.IsInno7) {
                $IsccCmd = $PathIscc
            }
        }
    }

    if (-not $IsccCmd -and -not $RequireInno7) {
        $LegacyCandidates = @(
            "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe",
            "$env:ProgramFiles\Inno Setup 6\ISCC.exe",
            "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe"
        )
        $IsccCmd = $LegacyCandidates | Where-Object { Test-Path $_ } | Select-Object -First 1
        if ($IsccCmd) {
            Write-Warning "Using legacy Inno Setup 6 at $IsccCmd; Inno Setup 7.1.1 (64-bit) is required for official releases."
        }
    }

    if (-not $IsccCmd) {
        throw "Inno Setup 7 (64-bit ISCC.exe) not found. Install via: winget install --id JRSoftware.InnoSetup.7 --version 7.1.1 --architecture x64 -e"
    }

    $IsccInfo = Get-InnoDetectedMajorAndLabel $IsccCmd
    if ($RequireInno7 -and -not $IsccInfo.IsInno7) {
        throw "Inno Setup 7.x is required when -RequireInno7 is set, found '$($IsccInfo.Label)' at $IsccCmd"
    }

    Write-Host "Compiling Windows Setup Installer with $IsccCmd ($($IsccInfo.Label))..." -ForegroundColor Cyan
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

    $CliSetupBaseName = "altair-cli-$Tag-windows-x64-setup"
    $CliSetupName = "$CliSetupBaseName.exe"
    Write-Host "Compiling Standalone CLI Setup Installer with $IsccCmd ($($IsccInfo.Label))..." -ForegroundColor Cyan
    $CliIssPath = Join-Path $RepoRoot "packaging\windows\altair-cli-setup.iss"
    & $IsccCmd `
        "/DAppVersion=$Version" `
        "/DNumericVersion=$NumericVersion" `
        "/DCliSourceExe=$CliExePath" `
        "/DElevatorSourceExe=$ElevatorExePath" `
        "/DOutputDir=$DistAbs" `
        "/DOutputBaseFilename=$CliSetupBaseName" `
        $CliIssPath
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

    $Hashes = @(
        "$((Get-FileHash (Join-Path $DistAbs $SetupName) -Algorithm SHA256).Hash.ToLower())  $SetupName"
        "$((Get-FileHash (Join-Path $DistAbs $CliSetupName) -Algorithm SHA256).Hash.ToLower())  $CliSetupName"
        "$((Get-FileHash (Join-Path $DistAbs $PortableName) -Algorithm SHA256).Hash.ToLower())  $PortableName"
    )
    $Hashes | Out-File -Encoding ascii (Join-Path $DistAbs "SHA256SUMS.txt")

    Write-Host "Created artifacts in ${DistAbs}:" -ForegroundColor Green
    Write-Host "  - $SetupName"
    Write-Host "  - $CliSetupName"
    Write-Host "  - $PortableName"
    Write-Host "  - SHA256SUMS.txt"
}
finally {
    Pop-Location
}

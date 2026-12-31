$ErrorActionPreference = 'Stop'

$packageName  = 'altair-cli'
$version      = '0.7.1'
$url64        = "https://github.com/dcryptoniun/AltairAppStore/releases/download/v$version/altair-cli-v$version-windows-x64-setup.exe"
$checksum64   = 'REPLACE_WITH_RELEASE_SHA256'

$packageArgs = @{
  packageName    = $packageName
  fileType       = 'EXE'
  url64bit       = $url64
  checksum64     = $checksum64
  checksumType64 = 'sha256'
  silentArgs     = '/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /SP- /ALLUSERS /TASKS=addtopath'
  validExitCodes = @(0)
  softwareName   = 'Altair CLI*'
}

Install-ChocolateyPackage @packageArgs

$ErrorActionPreference = 'Stop'

$packageName  = 'altair-app-store'
$version      = '0.7.0'
$url64        = "https://github.com/dcryptoniun/AltairAppStore/releases/download/v$version/altair-v$version-windows-x64-setup.exe"
$checksum64   = '7dba52cbb33af16e9c746a02cdd555d4b95bd9fa85bebd7f6f6418f2ee35416b'

$packageArgs = @{
  packageName    = $packageName
  fileType       = 'EXE'
  url64bit       = $url64
  checksum64     = $checksum64
  checksumType64 = 'sha256'
  silentArgs     = '/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /SP- /ALLUSERS'
  validExitCodes = @(0)
  softwareName   = 'Altair App Store*'
}

Install-ChocolateyPackage @packageArgs

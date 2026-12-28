$ErrorActionPreference = 'Stop'

$packageName  = 'altair-app-store'
$version      = '0.7.1'
$url64        = "https://github.com/dcryptoniun/AltairAppStore/releases/download/v$version/altair-v$version-windows-x64-setup.exe"
$checksum64   = '7901c01ee4f3ed3e3a274bcdece1c8a41a710aab81d5b50e7cffa2500badbaba'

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

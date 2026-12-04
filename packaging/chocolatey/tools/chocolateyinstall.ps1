$ErrorActionPreference = 'Stop'

# Rewritten for every release by .github/workflows/packages.yml.
$version = '2.4.1'
$checksum = '06029de3aba10d379d91c58b112b19f0a9b1652e84e69544e18406400fecc9d9'

Install-ChocolateyPackage -PackageName $env:ChocolateyPackageName `
  -FileType 'msi' `
  -Url64bit "https://github.com/thirawat27/CHAMP/releases/download/v$version/CHAMP_${version}_x64_en-US.msi" `
  -Checksum64 $checksum `
  -ChecksumType64 'sha256' `
  -SilentArgs '/qn /norestart' `
  -ValidExitCodes @(0, 3010, 1641)

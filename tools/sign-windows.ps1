# Signs one Windows file with Raven Suite's code signing certificate (Azure Artifact Signing), so
# Windows names its publisher. Tauri runs it for the hub's program, its uninstaller and the
# installer while CI builds a release (bundle.windows.signCommand, which only CI passes in), before
# it signs the update: the update is then the signed installer.
#
# pwsh -File tools/sign-windows.ps1 FILE
#
# Needs signtool (Windows SDK), the Artifact Signing client (ARTIFACT_SIGNING_DLIB, its
# Azure.CodeSigning.Dlib.dll), its settings (ARTIFACT_SIGNING_METADATA) and an Azure CLI signed in
# with the right to sign. CI's Windows build sets all of these up.

param([Parameter(Mandatory = $true)][string]$File)
$ErrorActionPreference = 'Stop'

foreach ($name in 'ARTIFACT_SIGNING_DLIB', 'ARTIFACT_SIGNING_METADATA') {
  $path = [Environment]::GetEnvironmentVariable($name)
  if (-not $path -or -not (Test-Path $path)) { throw "$name does not name an existing file." }
}
$signtool = Get-ChildItem "${env:ProgramFiles(x86)}\Windows Kits\10\bin" -Recurse -Filter signtool.exe |
  Where-Object FullName -like '*\x64\*' | Sort-Object FullName -Descending | Select-Object -First 1
if (-not $signtool) { throw 'signtool.exe (Windows SDK) was not found.' }

& $signtool.FullName sign /fd SHA256 /tr http://timestamp.acs.microsoft.com /td SHA256 `
  /d 'Raven Suite' /du https://raven-suite.com/ `
  /dlib $env:ARTIFACT_SIGNING_DLIB /dmdf $env:ARTIFACT_SIGNING_METADATA $File
if ($LASTEXITCODE -ne 0) { throw "signtool could not sign $File (exit code $LASTEXITCODE)." }

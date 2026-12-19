<#
.SYNOPSIS
  Fails if any DLL that Waves.exe (or a DLL next to it) imports is neither in the
  package folder nor a part of Windows itself. Catches missing Qt, VLC, TagLib or
  Visual C++ runtime DLLs before a release reaches a clean PC.
#>
param([Parameter(Mandatory)][string]$Dist)

$ErrorActionPreference = 'Stop'
$dist = Resolve-Path $Dist
# The Visual C++ runtime is on the build machine's System32 but not on every PC,
# so it must be in the package.
$mustBundle = 'vcruntime140.dll', 'vcruntime140_1.dll', 'msvcp140.dll', 'msvcp140_1.dll', 'msvcp140_2.dll', 'concrt140.dll'
$system = Join-Path $env:WINDIR 'System32'

$present = @{}
Get-ChildItem $dist -Filter *.dll | ForEach-Object { $present[$_.Name.ToLower()] = $true }

$binaries = @(Get-ChildItem $dist -Include *.exe, *.dll -File -Recurse |
    Where-Object { $_.DirectoryName -eq $dist.Path -or $_.FullName -match '\\(platforms|styles|imageformats|iconengines|sqldrivers|tls|generic)\\' })
$missing = @{}
foreach ($bin in $binaries) {
    # dumpbin lists each imported DLL alone on an indented line.
    $deps = dumpbin /nologo /dependents $bin.FullName | Where-Object { $_ -match '^\s+\S+\.dll\s*$' } | ForEach-Object { $_.Trim() }
    foreach ($dep in $deps) {
        $name = $dep.ToLower()
        if ($present.ContainsKey($name)) { continue }
        if ($name -like 'api-ms-win-*' -or $name -like 'ext-ms-*') { continue }
        if (-not ($mustBundle -contains $name) -and (Test-Path (Join-Path $system $dep))) { continue }
        if (-not $missing.ContainsKey($dep)) { $missing[$dep] = @() }
        $missing[$dep] += $bin.Name
    }
}

Write-Host "Top-level files in the package:"
Get-ChildItem $dist -File | Sort-Object Name | ForEach-Object { Write-Host ("  {0,-40} {1,12:N0}" -f $_.Name, $_.Length) }

if ($missing.Count) {
    Write-Host "`nMissing DLLs:" -ForegroundColor Red
    foreach ($k in $missing.Keys) { Write-Host "  $k  (needed by $($missing[$k] -join ', '))" -ForegroundColor Red }
    exit 1
}
Write-Host "`nAll imported DLLs are in the package or part of Windows." -ForegroundColor Green

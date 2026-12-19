<#
.SYNOPSIS
  Builds Waves on a Windows PC and packages it into dist\Waves (same steps as CI).

.DESCRIPTION
  Needs: Visual Studio 2022 or its Build Tools with "Desktop development with C++",
  CMake and Ninja (both come with Visual Studio), Git, Python 3 (only if Qt has to be
  downloaded) and an internet connection the first time.

  Everything it downloads goes into .deps\ inside the repo:
    - Qt 6.8 (via aqtinstall) unless -QtDir points at an existing Qt
    - vcpkg + TagLib unless -VcpkgRoot / $env:VCPKG_ROOT points at one
    - VideoLAN's official VLC 3.0 build, for libVLC and its plugins

.EXAMPLE
  powershell -ExecutionPolicy Bypass -File scripts\build-windows.ps1
  .\dist\Waves\Waves.exe
#>
param(
    [string]$QtDir = "",
    [string]$VcpkgRoot = $env:VCPKG_ROOT,
    [string[]]$VlcVersions = @("3.0.24", "3.0.23", "3.0.22", "3.0.21"),
    [switch]$NoZip
)

$ErrorActionPreference = "Stop"
$repo = Resolve-Path (Join-Path $PSScriptRoot "..")
$deps = Join-Path $repo ".deps"
New-Item -ItemType Directory -Force $deps | Out-Null
Set-Location $repo

function Step($text) { Write-Host "`n==> $text" -ForegroundColor Cyan }

# --- Visual Studio developer environment -------------------------------------
if (-not $env:VCINSTALLDIR) {
    Step "Loading the Visual Studio build environment"
    $vswhere = "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe"
    if (-not (Test-Path $vswhere)) { throw "Visual Studio 2022 (or Build Tools) with C++ is required." }
    $vs = & $vswhere -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
    if (-not $vs) { throw "Visual Studio with the C++ workload was not found." }
    Import-Module (Join-Path $vs "Common7\Tools\Microsoft.VisualStudio.DevShell.dll")
    Enter-VsDevShell -VsInstallPath $vs -SkipAutomaticLocation -DevCmdArguments "-arch=x64 -host_arch=x64" | Out-Null
}

# --- Qt ----------------------------------------------------------------------
if (-not $QtDir) {
    $QtDir = Get-ChildItem "C:\Qt\6.8*\msvc2022_64", (Join-Path $deps "Qt\6.8*\msvc2022_64") -Directory -ErrorAction SilentlyContinue |
        Sort-Object Name -Descending | Select-Object -First 1 -ExpandProperty FullName
}
if (-not $QtDir) {
    Step "Downloading Qt 6.8 (one-time, about 1 GB)"
    python -m pip install --user --upgrade aqtinstall | Out-Null
    $qtVersion = (python -m aqt list-qt windows desktop --spec 6.8 --latest-version).Trim()
    python -m aqt install-qt windows desktop $qtVersion win64_msvc2022_64 -O (Join-Path $deps "Qt")
    $QtDir = Join-Path $deps "Qt\$qtVersion\msvc2022_64"
}
Write-Host "Qt: $QtDir"

# --- vcpkg + TagLib ----------------------------------------------------------
if (-not $VcpkgRoot) { $VcpkgRoot = Join-Path $deps "vcpkg" }
if (-not (Test-Path (Join-Path $VcpkgRoot "vcpkg.exe"))) {
    Step "Setting up vcpkg"
    if (-not (Test-Path $VcpkgRoot)) { git clone --depth 1 https://github.com/microsoft/vcpkg $VcpkgRoot }
    & (Join-Path $VcpkgRoot "bootstrap-vcpkg.bat") -disableMetrics
}
Step "Installing TagLib"
& (Join-Path $VcpkgRoot "vcpkg.exe") install taglib:x64-windows
if ($LASTEXITCODE -ne 0) { throw "vcpkg failed to install TagLib" }

# --- libVLC ------------------------------------------------------------------
$vlcRoot = Get-ChildItem (Join-Path $deps "vlc") -Directory -ErrorAction SilentlyContinue | Select-Object -First 1 -ExpandProperty FullName
if (-not $vlcRoot) {
    Step "Downloading libVLC"
    $archive = Join-Path $deps "vlc.7z"
    $ok = $false
    foreach ($v in $VlcVersions) {
        $url = "https://download.videolan.org/pub/videolan/vlc/$v/win64/vlc-$v-win64.7z"
        Write-Host "Trying $url"
        curl.exe -fsSL --retry 3 -o $archive $url
        if ($LASTEXITCODE -eq 0) { $ok = $true; break }
    }
    if (-not $ok) { throw "Could not download VLC from VideoLAN." }
    $sevenZip = Get-Command 7z -ErrorAction SilentlyContinue
    if ($sevenZip) {
        & 7z x $archive "-o$(Join-Path $deps 'vlc')" | Out-Null
    } else {
        tar -xf $archive -C (New-Item -ItemType Directory -Force (Join-Path $deps "vlc")).FullName
    }
    $vlcRoot = Get-ChildItem (Join-Path $deps "vlc") -Directory | Select-Object -First 1 -ExpandProperty FullName
}
$lib = Join-Path $vlcRoot "sdk\lib\libvlc.lib"
if (-not (Test-Path $lib)) {
    Step "Creating libvlc.lib from libvlc.dll"
    $exports = dumpbin /exports (Join-Path $vlcRoot "libvlc.dll") |
        Select-String '^\s+\d+\s+[0-9A-F]+\s+[0-9A-F]+\s+(\S+)' | ForEach-Object { $_.Matches[0].Groups[1].Value }
    $def = Join-Path $deps "libvlc.def"
    "LIBRARY libvlc`nEXPORTS`n" + ($exports -join "`n") | Set-Content -Encoding ascii $def
    lib /nologo /def:$def /out:$lib /machine:x64
}
Write-Host "libVLC: $vlcRoot"

# --- Build -------------------------------------------------------------------
Step "Building Waves"
cmake -S . -B build-win -G Ninja -DCMAKE_BUILD_TYPE=Release `
    -DCMAKE_PREFIX_PATH="$QtDir" `
    -DCMAKE_TOOLCHAIN_FILE="$VcpkgRoot/scripts/buildsystems/vcpkg.cmake" `
    -DVCPKG_TARGET_TRIPLET=x64-windows `
    -DLIBVLC_SDK_DIR="$vlcRoot/sdk"
if ($LASTEXITCODE -ne 0) { throw "CMake configure failed" }
cmake --build build-win
if ($LASTEXITCODE -ne 0) { throw "Build failed" }

# --- Package -----------------------------------------------------------------
Step "Packaging into dist\Waves"
$dist = Join-Path $repo "dist\Waves"
if (Test-Path $dist) { Remove-Item $dist -Recurse -Force }
New-Item -ItemType Directory -Force $dist | Out-Null
Copy-Item build-win\Waves.exe $dist
Copy-Item build-win\*.dll $dist
Copy-Item (Join-Path $VcpkgRoot "installed\x64-windows\bin\*.dll") $dist
& (Join-Path $QtDir "bin\windeployqt.exe") --release --qmldir qml --no-translations --no-opengl-sw --no-system-d3d-compiler (Join-Path $dist "Waves.exe")
Get-ChildItem (Join-Path $dist "sqldrivers") -Filter *.dll | Where-Object Name -ne "qsqlite.dll" | Remove-Item
Remove-Item (Join-Path $dist "vc_redist*.exe") -ErrorAction SilentlyContinue
Remove-Item (Join-Path $dist "qmltooling") -Recurse -ErrorAction SilentlyContinue
Copy-Item (Join-Path $vlcRoot "libvlc.dll"), (Join-Path $vlcRoot "libvlccore.dll") $dist
Copy-Item (Join-Path $vlcRoot "plugins") $dist -Recurse
$crt = Get-ChildItem "$env:VCToolsRedistDir\x64" -Directory -Filter "Microsoft.VC*.CRT" -ErrorAction SilentlyContinue | Sort-Object Name -Descending | Select-Object -First 1
if ($crt) { Copy-Item "$($crt.FullName)\*.dll" $dist }
else {
    foreach ($f in "vcruntime140.dll", "vcruntime140_1.dll", "msvcp140.dll", "msvcp140_1.dll", "msvcp140_2.dll", "concrt140.dll") {
        Copy-Item (Join-Path "$env:WINDIR\System32" $f) $dist -ErrorAction SilentlyContinue
    }
}
& (Join-Path $repo "scripts\check-deps.ps1") -Dist $dist
New-Item -ItemType Directory -Force (Join-Path $dist "licenses") | Out-Null
Copy-Item LICENSE (Join-Path $dist "licenses\Waves-GPL-3.0.txt")
Copy-Item README.md, THIRD_PARTY_NOTICES.md $dist
if (Test-Path (Join-Path $vlcRoot "COPYING.txt")) { Copy-Item (Join-Path $vlcRoot "COPYING.txt") (Join-Path $dist "licenses\VLC-COPYING.txt") }
if (-not $NoZip) { Compress-Archive -Path $dist -DestinationPath (Join-Path $repo "dist\Waves-windows-x64.zip") -Force }

Write-Host "`nDone. Run: $dist\Waves.exe" -ForegroundColor Green

# ONNX Runtime이 쓰는 Visual C++ 런타임 DLL 4개를 src-tauri/redist/ 로 복사한다.
# Microsoft 재배포 파일이라 저장소에는 넣지 않고, 설치된 Visual Studio(또는 Build Tools)에서 가져온다.
# 사용: powershell -File scripts/redist.ps1   (npm run dev/build 전에 한 번)
$ErrorActionPreference = 'Stop'

$repo = Split-Path -Parent $PSScriptRoot
$dest = Join-Path $repo 'src-tauri/redist'
$dlls = 'msvcp140.dll', 'msvcp140_1.dll', 'vcruntime140.dll', 'vcruntime140_1.dll'

$vswhere = "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe"
if (-not (Test-Path $vswhere)) { throw 'Visual Studio 또는 Build Tools(C++ 도구 포함)가 필요합니다' }
$vs = & $vswhere -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
if (-not $vs) { throw 'C++ 도구가 있는 Visual Studio를 찾지 못했습니다' }

# 가장 최신 버전의 x64 CRT 폴더 (onecore 말고 일반 데스크톱용)
$crt = Get-ChildItem (Join-Path $vs 'VC\Redist\MSVC') -Directory |
    Sort-Object { [version]($_.Name -replace '^v', '0.') } -Descending |
    ForEach-Object { Get-ChildItem (Join-Path $_.FullName 'x64') -Directory -Filter 'Microsoft.VC*.CRT' -ErrorAction SilentlyContinue } |
    Select-Object -First 1
if (-not $crt) { throw "x64 CRT 폴더를 찾지 못했습니다: $vs\VC\Redist\MSVC" }

New-Item -ItemType Directory -Force $dest | Out-Null
foreach ($dll in $dlls) { Copy-Item (Join-Path $crt.FullName $dll) $dest -Force }
Write-Host "복사함: $($crt.FullName) -> $dest" -ForegroundColor Green

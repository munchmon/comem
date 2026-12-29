# 서명된 설치 파일과 latest.json을 만든다. 절차는 docs/UPDATE.md 참고.
# 사용: powershell -File scripts/release.ps1
$ErrorActionPreference = 'Stop'

$repo = Split-Path -Parent $PSScriptRoot
$conf = Get-Content (Join-Path $repo 'src-tauri/tauri.conf.json') -Raw -Encoding UTF8 | ConvertFrom-Json
$version = $conf.version

if (-not $env:TAURI_SIGNING_PRIVATE_KEY) {
    $key = Join-Path $HOME '.tauri/bundle-updater.key'
    if (-not (Test-Path $key)) { throw "서명 키가 없습니다: $key (docs/UPDATE.md 참고)" }
    $env:TAURI_SIGNING_PRIVATE_KEY = $key
}
if (-not $env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD) {
    $secure = Read-Host '키 비밀번호' -AsSecureString
    $env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD = [Runtime.InteropServices.Marshal]::PtrToStringAuto(
        [Runtime.InteropServices.Marshal]::SecureStringToBSTR($secure))
}

# Visual Studio 개발자 셸에서 빌드한다. Professional이 있으면 그것을 (설치에 따라 Community의 C++ 도구가
# 불완전한 경우가 있어서), 없으면 C++ 도구가 있는 다른 설치(Build Tools 등)를 쓴다.
$vs = 'C:\Program Files\Microsoft Visual Studio\18\Professional'
if (-not (Test-Path $vs)) {
    $vswhere = "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe"
    $vs = & $vswhere -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
}
& (Join-Path $PSScriptRoot 'redist.ps1')   # 함께 설치할 Visual C++ 런타임 DLL
Import-Module (Join-Path $vs 'Common7\Tools\Microsoft.VisualStudio.DevShell.dll')
Enter-VsDevShell -VsInstallPath $vs -Arch amd64 -SkipAutomaticLocation | Out-Null

Push-Location $repo
try {
    npx tauri build --bundles nsis
    if ($LASTEXITCODE -ne 0) { throw "빌드 실패 ($LASTEXITCODE)" }
} finally { Pop-Location }

$nsis = Join-Path $repo 'src-tauri/target/release/bundle/nsis'
$installer = "$($conf.productName)_${version}_x64-setup.exe"
$manifest = [ordered]@{
    version   = $version
    pub_date  = (Get-Date).ToUniversalTime().ToString('yyyy-MM-ddTHH:mm:ssZ')
    platforms = @{
        'windows-x86_64' = @{
            signature = (Get-Content (Join-Path $nsis "$installer.sig") -Raw).Trim()
            url       = "https://bundle.munchmon.cloud/downloads/copymem/$installer"
        }
    }
}
# BOM이 붙으면 업데이터가 JSON을 못 읽으므로 WriteAllText로 쓴다.
$latest = Join-Path $nsis 'latest.json'
[IO.File]::WriteAllText($latest, ($manifest | ConvertTo-Json -Depth 4))
Write-Host "완료: $installer 먼저, 그다음 latest.json 을 올리세요 ($nsis)" -ForegroundColor Green

$mingw = "$env:LOCALAPPDATA\Microsoft\WinGet\Packages\BrechtSanders.WinLibs.POSIX.UCRT_Microsoft.Winget.Source_8wekyb3d8bbwe\mingw64\bin"
if (Test-Path $mingw) {
    $env:Path = "$mingw;$env:Path"
}
Set-Location $PSScriptRoot
Write-Host "Iniciando VetCare em http://127.0.0.1:3000 ..." -ForegroundColor Green
cargo run --offline

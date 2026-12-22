$ErrorActionPreference = "Stop"
Set-Location $PSScriptRoot
if (Test-Path node_modules/.bin/sass.cmd) {
    npm run styles
    if ($LASTEXITCODE) { throw "SCSS compilation failed" }
}
$rc = Get-ChildItem "${env:ProgramFiles(x86)}\Windows Kits\10\bin\*\x64\rc.exe" | Sort-Object FullName -Descending | Select-Object -First 1
if (!$rc) { throw "Windows SDK resource compiler missing" }
New-Item -ItemType Directory -Force target | Out-Null
& $rc.FullName /nologo /fo target\rustseek.res assets\rustseek.rc
if ($LASTEXITCODE) { throw "Icon compilation failed" }
cargo rustc --release --bin preview --features desktop -- -C "link-arg=$PSScriptRoot\target\rustseek.res"
if ($LASTEXITCODE) { throw "Build failed" }
Copy-Item target\release\preview.exe RustSeek.exe -Force


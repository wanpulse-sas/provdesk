#Requires -Version 5.1
param(
    [Parameter(Mandatory)][string]$OutputDirectory,
    [string]$Python = 'python'
)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

$repo = (Resolve-Path (Join-Path $PSScriptRoot '../..')).Path
$output = [IO.Directory]::CreateDirectory($OutputDirectory).FullName
$work = Join-Path $output ('build-' + [guid]::NewGuid().ToString('N'))
$crate = Join-Path $work 'libs/portable'
$res = Join-Path $work 'res'
$payload = Join-Path $work 'payload'
foreach ($dir in @($crate, $res, $payload)) {
    $null = [IO.Directory]::CreateDirectory($dir)
}

# Build just the portable crate with its production resources and workspace dependency versions.
foreach ($item in @('Cargo.toml', 'build.rs', 'src')) {
    Copy-Item -LiteralPath (Join-Path "$repo/libs/portable" $item) -Destination $crate -Recurse
}
Copy-Item -LiteralPath "$repo/Cargo.lock" -Destination $crate
Add-Content -LiteralPath "$crate/Cargo.toml" -Value "`n[workspace]" -Encoding ASCII
foreach ($name in @('manifest.xml', 'icon.ico')) {
    Copy-Item -LiteralPath (Join-Path "$repo/res" $name) -Destination $res
}
$probe = Join-Path $payload ('ProVdeskProbe' + [guid]::NewGuid().ToString('N') + '.exe')
rustc --edition 2021 "$PSScriptRoot/fixtures/silent_install_child.rs" -o $probe
if ($LASTEXITCODE -ne 0) { throw 'Could not compile the test child.' }
# The wrapper compares this file before refreshing its optional privacy-mode helper.
# Including the matching OS file avoids its normal system-wide taskkill in the test.
Copy-Item -LiteralPath "$env:SystemRoot/System32/RuntimeBroker.exe" -Destination "$payload/RuntimeBroker_rustdesk.exe"
# The standalone probe does not load this file. The production wrapper checks its package digest.
Set-Content -LiteralPath "$payload/librustdesk.dll" -Value 'test core DLL fixture' -Encoding ASCII
& $Python "$repo/libs/portable/generate.py" --package "$crate/data.bin" --folder $payload --executable $probe --level 1
if ($LASTEXITCODE -ne 0) { throw 'Could not generate the test payload.' }
Set-Content -LiteralPath "$crate/app_metadata.toml" -Value 'timestamp = 1' -Encoding ASCII

$target = Join-Path $output 'target'
$compilerHost = rustc -vV | Select-String '^host: (\S+)$'
if ($LASTEXITCODE -ne 0 -or !$compilerHost) { throw 'Could not identify the Rust host target.' }
$triple = $compilerHost.Matches[0].Groups[1].Value
$previousAppName = $env:RUSTDESK_APP_NAME
$env:RUSTDESK_APP_NAME = 'ProVdesk'
Push-Location $crate
try {
    # Cargo prunes unrelated workspace packages from this disposable copy of the lock.
    cargo test --target $triple --target-dir $target
    if ($LASTEXITCODE -ne 0) { throw 'Portable launcher regression tests failed.' }
    cargo build --locked --target $triple --target-dir $target
    if ($LASTEXITCODE -ne 0) { throw 'Could not build the portable test wrapper.' }
    Copy-Item -LiteralPath "$target/$triple/debug/rustdesk-portable-packer.exe" -Destination "$output/ProVdesk.exe" -Force
    Set-Content -LiteralPath "$output/probe-name.txt" -Value ([IO.Path]::GetFileNameWithoutExtension($probe)) -Encoding ASCII
} finally {
    Pop-Location
    $env:RUSTDESK_APP_NAME = $previousAppName
}

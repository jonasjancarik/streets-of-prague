param([string]$ToolchainRoot='', [string]$WasmBindgen='wasm-bindgen')
$ErrorActionPreference='Stop'
$browserRepo=Split-Path $PSScriptRoot -Parent
if(!$ToolchainRoot){$ToolchainRoot=$browserRepo}
$browserToolchain=(Resolve-Path -LiteralPath $ToolchainRoot).Path
$browserVersion=& $WasmBindgen --version
if($LASTEXITCODE -ne 0 -or $browserVersion -ne 'wasm-bindgen 0.2.130'){throw 'This locked host requires wasm-bindgen-cli0.2.130'}
$env:CARGO_TARGET_DIR=Join-Path $browserRepo 'rust/target-browser'
& (Join-Path $browserToolchain 'scripts/rust.ps1') build --manifest-path (Join-Path $browserRepo 'rust/Cargo.toml') -p sop-web --release --target wasm32-unknown-unknown -j 2 --locked --offline
if($LASTEXITCODE -ne 0){exit $LASTEXITCODE}
& $WasmBindgen --target web --out-dir (Join-Path $browserRepo 'rust/browser/pkg') --out-name sop_web (Join-Path $env:CARGO_TARGET_DIR 'wasm32-unknown-unknown/release/sop_web.wasm')
exit $LASTEXITCODE

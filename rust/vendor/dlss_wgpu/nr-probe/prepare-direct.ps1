# Windows x64, PowerShell 7. Build a local DLL containing only the NGX SDK
# exports needed by the Rust game. No service, installation or registry changes.
param(
    [Parameter(Mandatory)][string]$Model,
    [Parameter(Mandatory)][string]$SdkLib,
    [Parameter(Mandatory)][string]$MsvcLibDir,
    [Parameter(Mandatory)][string]$Game,
    [Parameter(Mandatory)][string]$Destination
)
$ErrorActionPreference = 'Stop'
if (Test-Path -LiteralPath $Destination) { throw 'Choose a new private directory' }
$Model = (Resolve-Path -LiteralPath $Model).Path
$SdkLib = (Resolve-Path -LiteralPath $SdkLib).Path
$Game = (Resolve-Path -LiteralPath $Game).Path
$MsvcLibDir = (Resolve-Path -LiteralPath $MsvcLibDir).Path
$s = Get-AuthenticodeSignature -LiteralPath $Model
if ($s.Status -ne 'Valid' -or $s.SignerCertificate.Subject -notmatch '^CN=NVIDIA Corporation,') {
    throw 'Expected a valid NVIDIA signature'
}
$expected = '2BC19BC09A7B89DD44F73E2AC0108FCC586E2154BDD0830F242F4F040E28789F'
if ((Get-FileHash -LiteralPath $Model).Hash -ne $expected) {
    throw 'Expected the signed 310.9.16.0 runtime in native/libraries'
}
if ((Get-FileHash -LiteralPath $SdkLib).Hash -ne 'BC43DF9EC032004FDE681D3E3AFD01CDE239E03A0125B822E88674C84287F99C') {
    throw 'Expected nvsdk_ngx_d.lib from NVIDIA/DLSS 9981c6350dc58c0ce21f024fd65e31e851c31689'
}
# Use the same LLVM/MinGW and Rust toolchain as the game. MSVC CRT startup
# and import libs are needed only to link the official Microsoft ABI library.
$lld = Join-Path (rustc --print sysroot) 'lib/rustlib/x86_64-pc-windows-gnullvm/bin/rust-lld.exe'
$libs = Split-Path (clang --print-file-name=libkernel32.a) -Parent
$crt = foreach ($name in 'msvcrt.lib','msvcprt.lib','vcruntime.lib','oldnames.lib') {
    (Get-Item -LiteralPath (Join-Path $MsvcLibDir $name)).FullName
}
$dir = New-Item -ItemType Directory -Path $Destination
Push-Location $dir.FullName
try {
    $names = llvm-readobj --coff-exports "$env:SystemRoot/System32/ucrtbase.dll" |
        Select-String '^  Name: (.+)' | ForEach-Object { $_.Matches[0].Groups[1].Value }
    if ($LASTEXITCODE -or !$names) { throw 'Missing UCRT exports' }
    Set-Content ucrtbase.def -Value (@('LIBRARY ucrtbase.dll','EXPORTS') + $names)
    dlltool -m i386:x86-64 -d ucrtbase.def -l libucrtbase.a
    if ($LASTEXITCODE) { throw 'UCRT import library failed' }
    & $lld -flavor link /dll /machine:x64 /out:ngxsdk.dll /noimplib "/def:$PSScriptRoot/ngx-exports.def" /nodefaultlib "/libpath:$libs" $SdkLib @crt libucrtbase.a libkernel32.a libuser32.a libadvapi32.a libcrypt32.a libwintrust.a libshlwapi.a libversion.a libole32.a
    if ($LASTEXITCODE) { throw 'NGX SDK export library failed' }
    Set-Content ngxsdk.sha256 -Value (Get-FileHash ngxsdk.dll).Hash -Encoding utf8NoBOM
    Copy-Item -LiteralPath $Model -Destination nvngx_dlssnr.dll
    if ((Get-FileHash nvngx_dlssnr.dll).Hash -ne $expected) { throw 'Unexpected model copy' }
    Copy-Item -LiteralPath $Game -Destination sop-nr.exe
} finally {
    Pop-Location
}
Write-Host "Staged $($dir.FullName)"

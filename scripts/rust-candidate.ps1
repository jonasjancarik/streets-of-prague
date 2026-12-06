# Use the canonical portable toolchain, including when -Source names a fixed worker slot.
param(
 [Parameter(Mandatory=$true)][string]$Action,
 [Parameter(Mandatory=$true)][string]$Batch,
 [string]$Root=(Split-Path $PSScriptRoot -Parent),
 [string]$Source=$Root,
 [string]$Slot='integration',
 [Parameter(ValueFromRemainingArguments=$true)][string[]]$Rest
)
$ErrorActionPreference='Stop'
& node (Join-Path $PSScriptRoot 'rust-candidate.mjs') $Action --batch $Batch --root $Root --source $Source --slot $Slot @Rest
exit $LASTEXITCODE

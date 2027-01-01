$ErrorActionPreference = 'Stop'
$previous = $env:CARGO_ENCODED_RUSTFLAGS
Push-Location (Split-Path -Parent $PSScriptRoot)
try {
    $flags = @()
    if ($previous) {
        $flags += $previous
    } elseif ($env:RUSTFLAGS) {
        $flags += ($env:RUSTFLAGS -split ' +')
    }
    $flags += "--remap-path-prefix=$env:USERPROFILE=home"
    $flags += "--remap-path-prefix=$($PWD.Path)=refboard"
    $env:CARGO_ENCODED_RUSTFLAGS = $flags -join [char]31
    cargo build --release --locked @args
    if ($LASTEXITCODE) { throw "Release build failed ($LASTEXITCODE)" }
} finally {
    $env:CARGO_ENCODED_RUSTFLAGS = $previous
    Pop-Location
}

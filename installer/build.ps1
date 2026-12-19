param([string]$Compiler='ISCC.exe',[switch]$SkipBuild)
$ErrorActionPreference='Stop'
Push-Location (Split-Path -Parent $PSScriptRoot)
$previous=$env:CARGO_ENCODED_RUSTFLAGS
try {
    New-Item -ItemType Directory -Force dist | Out-Null
    if(!$SkipBuild){
        $env:CARGO_ENCODED_RUSTFLAGS=("--remap-path-prefix=$env:USERPROFILE=/build","--remap-path-prefix=$PWD=/source","-Clink-arg=/PDBALTPATH:%_PDB%","-Ctarget-feature=+crt-static") -join [char]31
        cargo build --manifest-path nativa/Cargo.toml --release --locked --target x86_64-pc-windows-msvc --target-dir target/public
        if($LASTEXITCODE -ne 0){throw 'Error de compilación'}
        Copy-Item -LiteralPath target/public/x86_64-pc-windows-msvc/release/Notas.exe -Destination dist/Notas.exe -Force
    }
    $types=(Get-Content windows.ps1 | Where-Object {$_ -like '$types=*'}).Split('=')[1].Replace("'","").Split(',')
    $associations=Get-Content installer/types.iss -Raw
    foreach($type in $types){
        if(!$associations.Contains("Software\Classes\.$type\OpenWithProgids")){throw "Falta el tipo $type"}
    }
    & $Compiler /Q installer/Notas.iss
    if($LASTEXITCODE -ne 0){throw 'Error de Inno Setup'}
    $file=Get-Item dist/Notas-Setup-0.1.1-x64.exe
    $sum=(Get-FileHash $file.FullName -Algorithm SHA256).Hash.ToLowerInvariant()
    "$sum  $($file.Name)" | Set-Content dist/SHA256SUMS.txt -Encoding ascii
} finally {
    $env:CARGO_ENCODED_RUSTFLAGS=$previous
    Pop-Location
}


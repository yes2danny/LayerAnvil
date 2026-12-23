# Run from a clean Windows checkout. Only explicitly named, public files ship.
$ErrorActionPreference = "Stop"
$root = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
Push-Location $root
try {
    cargo build --release --locked
    if ($LASTEXITCODE) { throw "Native build failed" }
    cargo test --release --locked
    if ($LASTEXITCODE) { throw "Native checks failed" }
    $exe = Get-Item "target/release/layeranvil.exe"
    $version = (Get-Content "studio/Cargo.toml" | Select-String '^version = "([^"]+)"').Matches[0].Groups[1].Value
    $out = New-Item -ItemType Directory -Path "output" -Force
    $name = "LayerAnvil-Windows-x64-Rust-$version.zip"
    $stage = Join-Path $root (".local/stage-" + [guid]::NewGuid().ToString("N"))
    $package = Join-Path $stage "LayerAnvil"
    New-Item -ItemType Directory -Path $package -Force | Out-Null
    Copy-Item -LiteralPath $exe.FullName -Destination (Join-Path $package "LayerAnvil.exe")
    $public = @(
        "LICENSE", "LICENSES/CC-BY-NC-SA-4.0.txt", "LICENSES/PolyForm-Noncommercial-1.0.0.txt",
        "README.md", "MACBOOK_HANDOFF.md", "docs/build_08p.md", "docs/PRINT.md", "docs/build_08j.md",
        "docs/native-gallery.png", "docs/native-sprout.png", "studio/assets/anvil.png",
        "studio/tests/08o.json.gz", "examples/Nova.forge.json", "examples/Sprout.forge.json",
        "examples/Orbit/01-fit.3mf", "examples/Orbit/02-orbit.3mf", "examples/Orbit/design.orbit.json",
        "examples/Orbit/SPOILER.html", "examples/Orbit/SPOILER.txt", "examples/Orbit/checks.json"
    )
    foreach ($path in $public) {
        $dest = Join-Path $package $path
        New-Item -ItemType Directory -Force -Path (Split-Path -Parent $dest) | Out-Null
        Copy-Item -LiteralPath $path -Destination $dest
    }
    '@echo off','cd /d "%~dp0"','start "" "LayerAnvil.exe" --discover --companion' |
        Set-Content -Encoding Ascii -LiteralPath (Join-Path $package "Start LayerAnvil Discover.cmd")
    '@echo off','cd /d "%~dp0"','start "" /wait "LayerAnvil.exe" --stop-companion' |
        Set-Content -Encoding Ascii -LiteralPath (Join-Path $package "Stop LayerAnvil Companion.cmd")
    $zip = Join-Path $out.FullName $name
    Compress-Archive -LiteralPath $package -DestinationPath $zip -Force
    $sha = (Get-FileHash -LiteralPath $zip -Algorithm SHA256).Hash.ToLowerInvariant()
    "$sha  $name" | Set-Content -Encoding Ascii -LiteralPath "$zip.sha256"
    Write-Output $zip
    Write-Output $sha
} finally {
    Pop-Location
}

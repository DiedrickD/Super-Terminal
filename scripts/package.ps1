# Builds the ZIP and APK for a GitHub release in build\releases\v<version>. Nothing is installed or uploaded.
param([switch]$SkipBuild)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$tools = Join-Path $env:LOCALAPPDATA 'SuperTerminal-Toolchain'
$target = Join-Path $root 'build\release-target'
$version = (Select-String -LiteralPath "$root\native\Cargo.toml" -Pattern '^version = "([0-9.]+)"$').Matches.Groups[1].Value
$out = Join-Path $root "build\releases\v$version"
$name = "Super-Terminal-$version-windows-x64"
$package = Join-Path $out $name
$apk = Join-Path $root 'mobile\super-terminal.apk'
if (-not (Test-Path -LiteralPath $apk)) {throw 'Jalankan scripts\build-android.ps1 dulu.'}
$previous = @{}
foreach ($key in 'Path','CARGO_HOME','RUSTUP_HOME','CARGO_BUILD_JOBS','CARGO_TARGET_DIR','CARGO_ENCODED_RUSTFLAGS') {
    $previous[$key] = [Environment]::GetEnvironmentVariable($key, 'Process')
}
Push-Location -LiteralPath (Join-Path $root 'native')
try {
    if (Test-Path -LiteralPath "$tools\cargo\bin\cargo.exe") {
        $env:CARGO_HOME = Join-Path $tools 'cargo'
        $env:RUSTUP_HOME = Join-Path $tools 'rustup'
        $env:Path = "$tools\mingw64\bin;$env:CARGO_HOME\bin;$env:Path"
        $env:CARGO_BUILD_JOBS = '4'
    }
    # Error messages name source files. Without this they would show the folders of whoever built the release.
    $cargo = if ($env:CARGO_HOME) {$env:CARGO_HOME} else {Join-Path $env:USERPROFILE '.cargo'}
    $env:CARGO_TARGET_DIR = $target
    $env:CARGO_ENCODED_RUSTFLAGS = "--remap-path-prefix=$cargo=cargo$([char]31)--remap-path-prefix=$root=super-terminal"
    if (-not $SkipBuild) {
        node.exe ..\scripts\mobile-icons.cjs
        node.exe --test ..\test\mobile.test.cjs
        if ($LASTEXITCODE -ne 0) {throw 'Uji akses HP gagal.'}
        cargo.exe build --release --locked
        if ($LASTEXITCODE -ne 0) {throw 'Kompilasi Rust gagal.'}
        cargo.exe test --release --locked
        if ($LASTEXITCODE -ne 0) {throw 'Uji Rust gagal.'}
    }
    if (Test-Path -LiteralPath $out) {Remove-Item -LiteralPath $out -Recurse -Force}
    New-Item -ItemType Directory -Path "$package\conpty","$package\mobile","$package\licenses" -Force | Out-Null
    $exe = Join-Path $package 'Super Terminal Rust.exe'
    Copy-Item -LiteralPath "$target\release\super-terminal.exe" -Destination $exe
    & '..\node_modules\rcedit\bin\rcedit-x64.exe' $exe --set-icon '..\app\logo.ico' --set-version-string ProductName 'Super Terminal Rust' --set-version-string FileDescription 'Super Terminal Rust' --set-file-version $version --set-product-version $version
    if ($LASTEXITCODE -ne 0) {throw 'Pemasangan ikon gagal.'}
    $dll = Get-ChildItem -LiteralPath "$target\release\build" -File -Filter 'WebView2Loader.dll' -Recurse | Where-Object { $_.Directory.Name -eq 'x64' } | Select-Object -First 1
    Copy-Item -LiteralPath $dll.FullName -Destination $package
    $console = & (Join-Path $PSScriptRoot 'conpty.ps1')
    foreach ($item in 'conpty.dll','OpenConsole.exe') {Copy-Item -LiteralPath (Join-Path $console $item) -Destination "$package\conpty"}
    foreach ($item in 'server.cjs','index.html','app.js','app.css','192.png','super-terminal.apk') {Copy-Item -LiteralPath "..\mobile\$item" -Destination "$package\mobile"}

    Copy-Item -LiteralPath '..\LICENSE' -Destination "$package\LICENSE.txt"
    foreach ($item in '@xterm/xterm','@xterm/addon-fit','@xterm/addon-webgl','@xterm/addon-unicode-graphemes','lucide-static','@fontsource-variable/inter','@fontsource/jetbrains-mono') {
        Copy-Item -LiteralPath "..\node_modules\$item\LICENSE" -Destination "$package\licenses\$($item.TrimStart('@') -replace '/','-').txt"
    }
    Copy-Item -LiteralPath "$PSScriptRoot\conpty-LICENSE.txt" -Destination "$package\licenses\Microsoft-ConPTY.txt"
    Copy-Item -LiteralPath "$PSScriptRoot\webview2-LICENSE.txt" -Destination "$package\licenses\Microsoft-WebView2.txt"
    # Every Rust library in the program, with its license. Equal texts are written once.
    $meta = (cargo.exe metadata --format-version 1 --locked --filter-platform x86_64-pc-windows-gnu | Out-String | ConvertFrom-Json)
    $texts = [ordered]@{}
    foreach ($crate in $meta.packages | Where-Object { $_.source } | Sort-Object name) {
        $files = Get-ChildItem -LiteralPath (Split-Path -Parent $crate.manifest_path) -File | Where-Object { $_.Name -match '^(LICEN[SC]E|COPYING|NOTICE|UNLICENSE)' }
        if (-not $files) {$texts["- $($crate.name)"] = @("$($crate.name) $($crate.version) ($($crate.license)) https://crates.io/crates/$($crate.name)")}
        foreach ($file in $files) {
            $text = ([IO.File]::ReadAllText($file.FullName) -replace "`r",'').Trim()
            $texts[$text] = @($texts[$text]) + "$($crate.name) $($crate.version) ($($crate.license))" | Where-Object { $_ }
        }
    }
    $body = foreach ($text in $texts.Keys) {($texts[$text] | Select-Object -Unique) -join "`n"; if (-not $text.StartsWith('- ')) {"`n$text"}; "`n$('=' * 80)`n"}
    [IO.File]::WriteAllText("$package\licenses\Rust-libraries.txt", ($body -join "`n"))
    [IO.File]::WriteAllText("$package\README.txt", (@(
        "Super Terminal $version for Windows x64",'',
        'Keep all files in this folder together, then open "Super Terminal Rust.exe".',
        'You need at least one agent CLI: Codex, Claude Code or Antigravity.',
        'Control from an Android phone also needs Node.js 20 or newer and a free ngrok account.','',
        'Biarkan semua berkas di folder ini tetap bersama, lalu buka "Super Terminal Rust.exe".','',
        'https://github.com/DiedrickD/Super-Terminal') -join "`r`n"))

    # The files people download must work on their own, so the test runs on the package itself.
    $test = Start-Process -FilePath $exe -ArgumentList '--smoke-test' -WindowStyle Hidden -PassThru
    if (-not $test.WaitForExit(60000) -or $test.ExitCode -ne 0) {throw 'Uji aplikasi dari paket gagal.'}
    $report = Get-Content -LiteralPath (Join-Path (Get-Content -LiteralPath "$env:TEMP\SuperTerminal-smoke-last.txt" -Raw) 'result.json') -Raw | ConvertFrom-Json
    if (-not $report.pass) {throw 'Uji aplikasi dari paket gagal.'}

    Compress-Archive -LiteralPath $package -DestinationPath "$out\$name.zip"
    $mobile = (Get-Content -LiteralPath '..\mobile\package.json' -Raw | ConvertFrom-Json).version
    Copy-Item -LiteralPath $apk -Destination "$out\Super-Terminal-Android-$mobile.apk"
    $sums = Get-ChildItem -LiteralPath $out -File | Sort-Object Name | ForEach-Object { "$((Get-FileHash -LiteralPath $_.FullName).Hash.ToLower())  $($_.Name)" }
    [IO.File]::WriteAllText("$out\SHA256SUMS.txt", ($sums -join "`n") + "`n")
    Get-ChildItem -LiteralPath $out -File | Select-Object Name,Length
} finally {
    foreach ($key in $previous.Keys) {[Environment]::SetEnvironmentVariable($key, $previous[$key], 'Process')}
    Pop-Location
}

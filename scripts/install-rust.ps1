param([switch]$Run,[switch]$SkipBuild)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$toolsDir = Join-Path $env:LOCALAPPDATA 'SuperTerminal-Toolchain'
$destination = Join-Path $env:LOCALAPPDATA 'Programs\Super Terminal Rust'
$marker = Join-Path $destination 'super-terminal-rust.txt'
$exe = Join-Path $destination 'Super Terminal Rust.exe'
$version = (Select-String -LiteralPath "$root\native\Cargo.toml" -Pattern '^version = "([0-9]+\.[0-9]+\.[0-9]+)"$').Matches.Groups[1].Value
if (-not $version) {throw 'Versi paket tidak ditemukan.'}
$previous = @{}
foreach ($key in 'Path','CARGO_HOME','RUSTUP_HOME','CARGO_BUILD_JOBS') {
    $previous[$key] = [Environment]::GetEnvironmentVariable($key, 'Process')
}
Push-Location -LiteralPath (Join-Path $root 'native')
try {
    if (Test-Path -LiteralPath "$toolsDir\cargo\bin\cargo.exe") {
        $env:CARGO_HOME = Join-Path $toolsDir 'cargo'
        $env:RUSTUP_HOME = Join-Path $toolsDir 'rustup'
        $env:Path = "$toolsDir\mingw64\bin;$env:CARGO_HOME\bin;C:\Program Files\Git\mingw64\bin;$env:Path"
        $env:CARGO_BUILD_JOBS = '4'
    }
    if (-not $SkipBuild) {
        node.exe ..\scripts\mobile-icons.cjs
        if ($LASTEXITCODE -ne 0) {throw 'Pembuatan ikon HP gagal.'}
        node.exe --test ..\test\mobile.test.cjs
        if ($LASTEXITCODE -ne 0) {throw 'Uji akses HP gagal.'}
        if (-not (Test-Path -LiteralPath '..\node_modules\@xterm\xterm\lib\xterm.js')) {
            throw 'Jalankan npm.cmd ci di folder SuperTerminal terlebih dahulu.'
        }
        if (-not (Test-Path -LiteralPath '..\app\logo.ico')) {
            node.exe ..\scripts\assets.cjs
            if ($LASTEXITCODE -ne 0) {throw 'Gagal membuat ikon.'}
        }
        foreach ($source in Get-ChildItem -LiteralPath '.\ui','..\app' -File -Filter '*.js') {
            node.exe --check $source.FullName
            if ($LASTEXITCODE -ne 0) {throw "JavaScript tidak valid di $($source.Name)."}
        }
        cargo.exe build --release --locked
        if ($LASTEXITCODE -ne 0) {throw 'Kompilasi Rust gagal.'}
        cargo.exe test --release --locked
        if ($LASTEXITCODE -ne 0) {throw 'Uji Rust gagal.'}
    }
    $release = (Resolve-Path -LiteralPath '.\target\release').Path
    $build = Join-Path $release 'super-terminal.exe'
    $dll = Get-ChildItem -LiteralPath "$release\build" -File -Filter 'WebView2Loader.dll' -Recurse |
        Where-Object { $_.Directory.Name -eq 'x64' } |
        Sort-Object LastWriteTime -Descending | Select-Object -First 1
    if (-not $dll -or -not (Test-Path -LiteralPath $build)) {throw 'Hasil build belum lengkap.'}
    Copy-Item -LiteralPath $dll.FullName -Destination $release -Force
    $test = Start-Process -FilePath $build -ArgumentList '--smoke-test' -WindowStyle Hidden -PassThru
    if (-not $test.WaitForExit(50000) -or $test.ExitCode -ne 0) {throw 'Uji aplikasi Windows gagal. Lihat folder SuperTerminal-smoke di TEMP.'}
    $resultDir = Get-Content -LiteralPath "$env:TEMP\SuperTerminal-smoke-last.txt" -Raw
    if ((Split-Path -Parent $resultDir) -ne $env:TEMP.TrimEnd('\') -or (Split-Path -Leaf $resultDir) -notmatch '^SuperTerminal-smoke-[0-9a-f-]{36}$') {
        throw 'Lokasi hasil pengujian tidak sesuai.'
    }
    $report = Get-Content -LiteralPath "$resultDir\result.json" -Raw | ConvertFrom-Json
    if (-not $report.pass) {throw 'Uji terminal dan akun gagal.'}
    $report | Format-List
    if (Test-Path -LiteralPath $destination) {
        if ((Get-Item -LiteralPath $destination).LinkType -or -not (Test-Path -LiteralPath $marker)) {
            throw 'Folder tujuan bukan instalasi Super Terminal Rust.'
        }
    } else {
        New-Item -ItemType Directory -Path $destination | Out-Null
    }
    $live = Get-Process -Name 'Super Terminal Rust' -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $exe }
    $resolved = (Resolve-Path -LiteralPath $destination).Path
    if ($resolved -ne $destination) {throw 'Folder tujuan berubah.'}
    $mobile = Join-Path $destination 'mobile'
    if ((Test-Path -LiteralPath $mobile) -and (Get-Item -LiteralPath $mobile).LinkType) {throw 'Folder HP tidak aman.'}
    New-Item -ItemType Directory -Path $mobile -Force | Out-Null
    foreach ($item in 'server.cjs','index.html','app.js','app.css','192.png') {
        Copy-Item -LiteralPath (Join-Path '..\mobile' $item) -Destination $mobile -Force
    }
    # Built separately by build-android.ps1, because it needs the Android SDK.
    if (Test-Path -LiteralPath '..\mobile\super-terminal.apk') {
        Copy-Item -LiteralPath '..\mobile\super-terminal.apk' -Destination $mobile -Force
    } else {Write-Warning 'Aplikasi Android belum dibuat. Jalankan scripts\build-android.ps1 supaya bisa diunduh dari halaman QR.'}
    $installedDll = Join-Path $destination 'WebView2Loader.dll'
    if (-not (Test-Path -LiteralPath $installedDll) -or
        (Get-FileHash -LiteralPath $installedDll).Hash -ne (Get-FileHash -LiteralPath $dll.FullName).Hash) {
        if ($live) {throw 'WebView2Loader.dll perlu diperbarui saat semua jendela Rust ditutup.'}
        Copy-Item -LiteralPath $dll.FullName -Destination $destination -Force
    }
    # Newer console host: faster typing and no torn frames. Windows' own is the fallback.
    try {
        $source = & (Join-Path $PSScriptRoot 'conpty.ps1')
        $console = Join-Path $destination 'conpty'
        New-Item -ItemType Directory -Path $console -Force | Out-Null
        foreach ($file in Get-ChildItem -LiteralPath $source -File) {
            $target = Join-Path $console $file.Name
            if (-not (Test-Path -LiteralPath $target) -or (Get-FileHash -LiteralPath $target).Hash -ne (Get-FileHash -LiteralPath $file.FullName).Hash) {
                Copy-Item -LiteralPath $file.FullName -Destination $target -Force
            }
        }
    } catch {Write-Warning "Konsol Microsoft terbaru tidak terpasang, memakai bawaan Windows. $($_.Exception.Message)"}
    $next = Join-Path $destination ("update-" + [guid]::NewGuid().ToString() + ".exe")
    Copy-Item -LiteralPath $build -Destination $next
    & '..\node_modules\rcedit\bin\rcedit-x64.exe' $next --set-icon '..\app\logo.ico' --set-version-string ProductName 'Super Terminal Rust' --set-version-string FileDescription 'Super Terminal Rust' --set-file-version $version --set-product-version $version
    if ($LASTEXITCODE -ne 0) {throw 'Pemasangan ikon gagal.'}
    if ((Get-Item -LiteralPath $next).VersionInfo.ProductVersion -ne $version) {
        throw 'Versi aplikasi hasil build tidak sesuai.'
    }
    $backup = $null
    if (Test-Path -LiteralPath $exe) {
        $old = Get-Item -LiteralPath $exe
        if ($old.LinkType -or $old.DirectoryName -ne $resolved -or $old.VersionInfo.ProductName -ne 'Super Terminal Rust') {
            throw 'Berkas aplikasi tidak dikenali.'
        }
        $name = 'previous-' + [guid]::NewGuid().ToString() + '.bak'
        $backup = Join-Path $destination $name
        Rename-Item -LiteralPath $old.FullName -NewName $name
    }
    try {
        Rename-Item -LiteralPath $next -NewName 'Super Terminal Rust.exe'
    } catch {
        if ($backup -and -not (Test-Path -LiteralPath $exe)) {
            Rename-Item -LiteralPath $backup -NewName 'Super Terminal Rust.exe'
        }
        throw
    }
    Set-Content -LiteralPath $marker -Value "super-terminal $version" -Encoding ascii
    # Two earlier versions are enough to go back. One that is still running cannot be deleted and stays.
    Get-ChildItem -LiteralPath $destination -File -Filter 'previous-*.bak' |
        Where-Object { $_.Name -match '^previous-[0-9a-f-]{36}\.bak$' } |
        Sort-Object LastWriteTime -Descending | Select-Object -Skip 2 |
        Remove-Item -Force -ErrorAction SilentlyContinue
    if ($live) {Write-Output "Versi $version siap saat aplikasi dibuka ulang. Sesi berjalan tetap aktif."}
    $licenses = Join-Path $destination 'licenses'
    New-Item -ItemType Directory -Path $licenses -Force | Out-Null
    foreach($package in '@xterm/xterm','@xterm/addon-fit','@xterm/addon-webgl','@xterm/addon-unicode-graphemes','lucide-static','@fontsource-variable/inter','@fontsource/jetbrains-mono') {
        $notice = Join-Path $licenses (($package -replace '/','-')+'.txt')
        Copy-Item -LiteralPath "..\node_modules\$package\LICENSE" -Destination $notice -Force
    }
    Copy-Item -LiteralPath (Join-Path $PSScriptRoot 'conpty-LICENSE.txt') -Destination (Join-Path $licenses 'Microsoft-ConPTY.txt') -Force
    $shell = New-Object -ComObject WScript.Shell
    # The old read-only preview refuses login and profile changes. Redirect its
    # original desktop shortcut without stopping any terminals still using it.
    $previewLink = Join-Path ([Environment]::GetFolderPath('Desktop')) 'Super Terminal 2.2.2 - Pratinjau.lnk'
    $previewExe = Join-Path $env:LOCALAPPDATA 'SuperTerminal\Preview-2.2.2\Super Terminal Preview.exe'
    if ((Test-Path -LiteralPath $previewLink -PathType Leaf) -and -not (Get-Item -LiteralPath $previewLink).LinkType) {
        $preview = $shell.CreateShortcut($previewLink)
        if ($preview.TargetPath -eq $previewExe -and -not $preview.Arguments) {
            $preview.TargetPath = $exe
            $preview.Description = 'Super Terminal Rust - jendela utama untuk terminal dan login akun'
            $preview.IconLocation = "$exe,0"
            $preview.Save()
            Write-Output "Pintasan Pratinjau kini membuka Super Terminal Rust. Jendela lama tetap berjalan."
        }
    }
    foreach ($folder in @([Environment]::GetFolderPath('Desktop'),[Environment]::GetFolderPath('Programs'),$root)) {
        $name = Join-Path $folder 'Super Terminal Rust.lnk'
        $shortcut = $shell.CreateShortcut($name)
        if ((Test-Path -LiteralPath $name) -and ($shortcut.TargetPath -ne $exe)) {
            throw "Pintasan sudah ada di $folder"
        }
        $shortcut.TargetPath = $exe
        $shortcut.WorkingDirectory = $env:USERPROFILE
        $shortcut.Description = 'Super Terminal Rust'
        $shortcut.IconLocation = "$exe,0"
        $shortcut.Save()
        Write-Output $name
    }
    # One desktop shortcut names the installed version. Older ones that open this program are replaced.
    $desktop = [Environment]::GetFolderPath('Desktop')
    foreach ($link in Get-ChildItem -LiteralPath $desktop -Filter 'Super Terminal *.lnk' -File) {
        if ($link.BaseName -match '^Super Terminal \d+\.\d+\.\d+$' -and $shell.CreateShortcut($link.FullName).TargetPath -eq $exe) {
            Remove-Item -LiteralPath $link.FullName
        }
    }
    $shortcut = $shell.CreateShortcut((Join-Path $desktop "Super Terminal $version.lnk"))
    $shortcut.TargetPath = $exe
    $shortcut.WorkingDirectory = $env:USERPROFILE
    $shortcut.Description = "Super Terminal $version"
    $shortcut.IconLocation = "$exe,0"
    $shortcut.Save()
    Write-Output "Super Terminal $version.lnk"
} finally {
    foreach($key in $previous.Keys){[Environment]::SetEnvironmentVariable($key,$previous[$key],'Process')}
    Pop-Location
}
if ($Run -and -not $live) {Start-Process -FilePath $exe -WorkingDirectory $env:USERPROFILE}

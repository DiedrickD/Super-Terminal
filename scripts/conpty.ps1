# Downloads Microsoft's current console host once and prints its folder.
# Windows keeps using its own console host when this fails.
$ErrorActionPreference = 'Stop'
$version = '1.24.261001001'
$hashes = @{
    'conpty.dll' = '5AFEA6C9480E2C7DFD195376DD10996B0AE25CDC6F014E6247FD8AEDC8C34852'
    'OpenConsole.exe' = '6F8E68DEC4E8E5E15A54ECC8AFA127B0E62139EDC004FFBB4892125FF01D5737'
}
$folder = Join-Path $env:LOCALAPPDATA "SuperTerminal-Toolchain\conpty-$version"
function Test-Files {
    foreach ($name in $hashes.Keys) {
        $file = Join-Path $folder $name
        if (-not (Test-Path -LiteralPath $file) -or (Get-FileHash -LiteralPath $file).Hash -ne $hashes[$name]) {return $false}
        $signature = Get-AuthenticodeSignature -LiteralPath $file
        if ($signature.Status -ne 'Valid' -or $signature.SignerCertificate.Subject -notmatch 'O=Microsoft Corporation') {return $false}
    }
    $true
}
if (-not (Test-Files)) {
    New-Item -ItemType Directory -Path $folder -Force | Out-Null
    $archive = Join-Path $folder 'package.zip'
    $ProgressPreference = 'SilentlyContinue'
    Invoke-WebRequest -UseBasicParsing -OutFile $archive "https://api.nuget.org/v3-flatcontainer/microsoft.windows.console.conpty/$version/microsoft.windows.console.conpty.$version.nupkg"
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    $zip = [IO.Compression.ZipFile]::OpenRead($archive)
    try {
        foreach ($path in 'runtimes/win-x64/native/conpty.dll','build/native/runtimes/x64/OpenConsole.exe') {
            $entry = $zip.GetEntry($path)
            [IO.Compression.ZipFileExtensions]::ExtractToFile($entry, (Join-Path $folder $entry.Name), $true)
        }
    } finally {$zip.Dispose()}
    Remove-Item -LiteralPath $archive
    if (-not (Test-Files)) {throw 'Berkas konsol Microsoft tidak lolos pemeriksaan.'}
}
$folder

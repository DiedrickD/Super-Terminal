$ErrorActionPreference = 'Stop'
$sourceRoot = Split-Path -Parent $PSScriptRoot
Push-Location -LiteralPath $sourceRoot
try {
  node .\scripts\assets.cjs
  if ($LASTEXITCODE -ne 0) { throw 'Pembuatan aset gagal.' }
  node .\scripts\package.cjs --install
  if ($LASTEXITCODE -ne 0) { throw 'Pemasangan gagal. Tutup Super Terminal sebelum memasang ulang.' }
  $destination = Join-Path $env:LOCALAPPDATA 'Programs\Super Terminal'
  $exe = Join-Path $destination 'Super Terminal.exe'
  $shell = New-Object -ComObject WScript.Shell
  $folders = @([Environment]::GetFolderPath('Desktop'),[Environment]::GetFolderPath('Programs'),$sourceRoot)
  foreach ($folder in $folders) {
    $name = Join-Path $folder 'Super Terminal.lnk'
    $shortcut = $shell.CreateShortcut($name)
    if ((Test-Path -LiteralPath $name) -and ($shortcut.TargetPath -ne $exe)) {
      throw "Pintasan dengan nama ini sudah ada di $folder"
    }
    $shortcut.TargetPath = $exe
    $shortcut.WorkingDirectory = $env:USERPROFILE
    $shortcut.Description = 'Super Terminal untuk Codex, Antigravity dan Claude Code'
    $shortcut.IconLocation = "$exe,0"
    $shortcut.Save()
    Write-Output $name
  }
} finally {
  Pop-Location
}

# Builds the Android companion with the Android SDK tools only. Gradle is not needed.
# The APK lands in mobile\ so the QR page on the PC can offer it as a download.
param([switch]$Install,[string]$Device)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$source = Join-Path $root 'android'
$out = Join-Path $root 'build\android'
$apk = Join-Path $root 'mobile\super-terminal.apk'
$tools = Join-Path $env:LOCALAPPDATA 'SuperTerminal-Toolchain\android'
$sdk = @($env:ANDROID_HOME, "$env:LOCALAPPDATA\Android\Sdk") | Where-Object { $_ -and (Test-Path -LiteralPath "$_\platforms\android-35\android.jar") } | Select-Object -First 1
if (-not $sdk) {throw 'Pasang Android SDK Platform 35 lewat Android Studio.'}
$build = Join-Path $sdk 'build-tools\35.0.0'
if (-not (Test-Path -LiteralPath "$build\aapt2.exe")) {throw 'Pasang Android SDK Build-Tools 35.0.0.'}
$platform = Join-Path $sdk 'platforms\android-35\android.jar'
$java = Split-Path -Parent (Get-Command javac.exe -ErrorAction Stop).Source
$version = (Get-Content -LiteralPath "$root\mobile\package.json" -Raw | ConvertFrom-Json).version
$parts = $version.Split('.') | ForEach-Object { [int]$_ }
$code = $parts[0] * 10000 + $parts[1] * 100 + $parts[2]
function Invoke-Tool {
    $name, $rest = $args
    & $name @rest
    if ($LASTEXITCODE -ne 0) {throw "$(Split-Path -Leaf $name) gagal."}
}

New-Item -ItemType Directory -Path $tools -Force | Out-Null
$zxing = Join-Path $tools 'core-3.5.3.jar'
$hash = '8D8064C1636FDAEF7189DD9055C7D59950A8940A12F2293956446EC3C109FD82'
if (-not (Test-Path -LiteralPath $zxing)) {
    $ProgressPreference = 'SilentlyContinue'
    Invoke-WebRequest -UseBasicParsing -OutFile $zxing 'https://repo1.maven.org/maven2/com/google/zxing/core/3.5.3/core-3.5.3.jar'
}
if ((Get-FileHash -LiteralPath $zxing).Hash -ne $hash) {throw 'Berkas ZXing tidak lolos pemeriksaan.'}

# Android only accepts an update signed with the same key, so it lives outside the repository.
$store = Join-Path $tools 'release.p12'
$pass = Join-Path $tools 'release.txt'
if (-not (Test-Path -LiteralPath $store)) {
    [IO.File]::WriteAllText($pass, [guid]::NewGuid().ToString('N') + [guid]::NewGuid().ToString('N'))
    Invoke-Tool "$java\keytool.exe" -genkeypair -keystore $store -storetype PKCS12 '-storepass:file' $pass -alias app -keyalg RSA -keysize 3072 -validity 10950 -dname 'CN=Super Terminal'
}

if (Test-Path -LiteralPath $out) {Remove-Item -LiteralPath $out -Recurse -Force}
New-Item -ItemType Directory -Path "$out\classes","$out\dex" -Force | Out-Null
Invoke-Tool "$build\aapt2.exe" compile --dir "$source\res" -o "$out\res.zip"
Invoke-Tool "$build\aapt2.exe" link "$out\res.zip" -I $platform --manifest "$source\AndroidManifest.xml" --java "$out\gen" --proguard "$out\rules.txt" --min-sdk-version 26 --target-sdk-version 35 --version-code $code --version-name $version -A "$source\licenses" -o "$out\base.apk"
$files = @(Get-ChildItem -LiteralPath "$source\src","$out\gen" -Recurse -File -Filter '*.java' | ForEach-Object { '"' + $_.FullName.Replace('\','/') + '"' })
[IO.File]::WriteAllLines("$out\files.txt", $files)
Invoke-Tool "$java\javac.exe" -encoding UTF-8 -source 17 -target 17 -nowarn '-Xlint:-options' '-Xlint:-deprecation' -classpath "$platform;$zxing" -d "$out\classes" "@$out\files.txt"
Invoke-Tool "$java\jar.exe" cf "$out\classes.jar" -C "$out\classes" .
Invoke-Tool "$java\java.exe" -Xmx512m -cp "$build\lib\d8.jar" com.android.tools.r8.R8 --release --min-api 26 --lib $platform --pg-conf "$out\rules.txt" --pg-conf "$source\rules.pro" --pg-map-output "$out\mapping.txt" --output "$out\dex" "$out\classes.jar" $zxing
Invoke-Tool "$java\jar.exe" uf "$out\base.apk" -C "$out\dex" classes.dex
Invoke-Tool "$build\zipalign.exe" -f 4 "$out\base.apk" "$out\aligned.apk"
Invoke-Tool "$java\java.exe" -jar "$build\lib\apksigner.jar" sign --ks $store --ks-pass "file:$pass" --out $apk "$out\aligned.apk"
Invoke-Tool "$java\java.exe" -jar "$build\lib\apksigner.jar" verify $apk
Remove-Item -LiteralPath "$apk.idsig" -ErrorAction SilentlyContinue
Write-Output ("Super Terminal $version untuk Android, {0:N0} KB: $apk" -f ((Get-Item -LiteralPath $apk).Length / 1KB))
if ($Install) {
    $target = if ($Device) {@('-s', $Device)} else {@()}
    Invoke-Tool "$sdk\platform-tools\adb.exe" @target install -r $apk
}

# Makes the package that people download: the program, its license and those of the packages in it.
# The result is in target/package. It never uploads anything.
#
#   ./scripts/release.ps1
$ErrorActionPreference = 'Stop'
Set-Location (Split-Path $PSScriptRoot -Parent)

function Stop-Release($why) {
    Write-Host "FAILED: $why" -ForegroundColor Red
    exit 1
}

# `-match` follows the language of Windows. In Turkish `I` and `i` are two letters, so it would not
# find `VCRUNTIME` or `license-mit`.
function Find-Text($text, $pattern) {
    [regex]::Match($text, $pattern, 'IgnoreCase, CultureInvariant').Value
}

# Whoever downloads the program must be able to find exactly its code.
if (git status --porcelain) { Stop-Release 'commit or put away your changes first' }
if ($LASTEXITCODE -ne 0) { Stop-Release 'git' }

$system = 'x86_64-pc-windows-msvc'
$version = (Select-String Cargo.toml -Pattern '^version = "(.+)"').Matches[0].Groups[1].Value
$cargo = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { "$HOME\.cargo" }
$root = (Get-Location).Path
$out = "$root\target\package"

Write-Host '== Build'
# Without the first flag the program needs a DLL that not every computer has. The others replace the
# folders of this computer, which would otherwise stand in every error message.
$flags = @(
    '-Ctarget-feature=+crt-static'
    "--remap-path-prefix=$(rustc --print sysroot)=rust"
    "--remap-path-prefix=$cargo\registry\src=packages"
    "--remap-path-prefix=$root=minddungeon"
)
$before = $env:CARGO_ENCODED_RUSTFLAGS
$env:CARGO_ENCODED_RUSTFLAGS = $flags -join [char]0x1F
# A folder of its own, or this build and the usual one would undo each other. With a named target the
# flags are not used for build scripts and macros, which cannot be built that way.
cargo build --release --locked --target $system --target-dir target/package-build
$failed = $LASTEXITCODE -ne 0
$env:CARGO_ENCODED_RUSTFLAGS = $before
if ($failed) { Stop-Release 'build' }
$exe = "$root\target\package-build\$system\release\minddungeon.exe"

Write-Host '== Look inside'
$inside = [Text.Encoding]::GetEncoding(28591).GetString([IO.File]::ReadAllBytes($exe))
$paths = [regex]::Matches($inside, '[A-Za-z]:[\\/]+Users[\\/][\x20-\x7e]{0,80}')
if ($paths.Count) {
    $paths.Value | Select-Object -Unique -First 10
    Stop-Release 'the program contains folders of this computer'
}
$dll = Find-Text $inside 'vcruntime\d+\.dll'
if ($dll) { Stop-Release "the program needs $dll" }
$info = (Get-Item $exe).VersionInfo
if ($info.ProductName -ne 'Mind Dungeon' -or $info.ProductVersion -ne $version) {
    Stop-Release 'the name or the version is missing in the program'
}

Write-Host '== Licenses'
$used = cargo tree --locked --edges normal --target $system --prefix none --format '{p}'
if ($LASTEXITCODE -ne 0) { Stop-Release 'list of packages' }
$used = $used | ForEach-Object { ($_ -split ' ')[0, 1] -join ' ' } | Sort-Object -Unique
$known = cargo metadata --locked --format-version 1 --filter-platform $system | ConvertFrom-Json
if ($LASTEXITCODE -ne 0) { Stop-Release 'details of the packages' }
$notices = [ordered]@{}
$bare = @()
foreach ($package in $known.packages | Sort-Object name, version) {
    $name = "$($package.name) v$($package.version)"
    if ($name -notin $used -or -not $package.source) { continue }
    if (-not $package.license) { Stop-Release "$name has no license" }
    $folder = Split-Path $package.manifest_path -Parent
    # Fonts carry their licenses next to them.
    $files = Get-ChildItem $folder -Recurse -Depth 2 -File |
        Where-Object { Find-Text $_.Name '^(licen[sc]e|copying|copyright|notice|unlicense)|^(ofl|ufl)\.txt$' }
    if (-not $files) { $bare += "$name ($($package.license)) $($package.repository)" }
    foreach ($file in $files) {
        $text = (Get-Content -LiteralPath $file.FullName -Raw -Encoding utf8).Replace("`r`n", "`n").Trim()
        if (-not $notices.Contains($text)) { $notices[$text] = @() }
        $notices[$text] += "$name ($($package.license))"
    }
}
$line = '=' * 80
$third = @("Mind Dungeon contains the packages below. Each text stands under the packages it belongs to.`n")
foreach ($text in $notices.Keys) {
    $third += "$line`n$(($notices[$text] | Select-Object -Unique) -join "`n")`n$line`n`n$text`n"
}
if ($bare) {
    if (-not ($notices.Keys | Where-Object { $_.Contains('Apache License') })) { Stop-Release 'no Apache License' }
    $third += "$line`nThese came without a text of their own. Where there is a choice, they are used under the`nApache License 2.0, which stands above.`n$line`n`n$($bare -join "`n")`n"
}

Write-Host '== Package'
if (Test-Path $out) { Remove-Item $out -Recurse }
$folder = "$out\Mind Dungeon"
New-Item -ItemType Directory $folder | Out-Null
Copy-Item $exe $folder
Copy-Item LICENSE "$folder\LICENSE.txt"
[IO.File]::WriteAllText("$folder\THIRD-PARTY.txt", ($third -join "`n"))
$zip = "$out\minddungeon-$version-windows-x64.zip"
Compress-Archive $folder $zip
$sum = (Get-FileHash $zip -Algorithm SHA256).Hash.ToLower()
[IO.File]::WriteAllText("$zip.sha256", "$sum  $(Split-Path $zip -Leaf)`n")

Write-Host "$zip" -ForegroundColor Green
Write-Host "SHA-256 $sum"
Write-Host "Made from commit $(git rev-parse --short HEAD)."
Write-Host "$($used.Count) packages, $($notices.Count) license texts, $($bare.Count) without a text. Nothing was uploaded."

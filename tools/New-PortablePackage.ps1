#requires -Version 7.2
<#
Build from the locked workspace with the Windows GNU toolchain or a configured MSVC prompt.
Use -PackOnly only after building and testing the exact release binaries.
#>
[CmdletBinding()]
param(
    [string] $ToolchainRoot,
    [switch] $Offline,
    [switch] $PackOnly,
    [ValidatePattern('^v[0-9]+\.[0-9]+\.[0-9]+(-[a-z0-9.]+)?$')]
    [string] $Version = 'v0.6.0'
)
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$oldPath = $env:PATH
$oldCargo = $env:CARGO_HOME
$oldFxc = $env:GPUI_FXC_PATH
$utf = [Text.UTF8Encoding]::new($false)
Push-Location -LiteralPath $root
try {
    if ($ToolchainRoot) {
        $tools = (Resolve-Path -LiteralPath $ToolchainRoot).ProviderPath
        $env:CARGO_HOME = Join-Path $tools 'cargo-home'
        $env:GPUI_FXC_PATH = Join-Path $tools 'fxc\fxc.exe'
        $env:PATH = "$tools\bin;$tools\lib\rustlib\x86_64-pc-windows-gnu\bin;$tools\w64devkit\bin;$oldPath"
    }
    $target = (rustc -vV | Select-String -Pattern '^host: ').Line.Substring(6)
    if ($target -notin @('x86_64-pc-windows-gnu','x86_64-pc-windows-msvc')) {
        throw 'Use a Windows x64 Rust host.'
    }
    $name = "LoreTrail-$Version-windows-x64"
    $dir = Join-Path $root "dist\$name"
    $archive = "$dir.zip"
    $cliDir = Join-Path $root "dist/LoreTrail-CLI-$Version-windows-x64"
    foreach ($candidate in @($dir,$archive,"$archive.sha256",$cliDir,"$cliDir.zip","$cliDir.zip.sha256")) {
        if (Test-Path -LiteralPath $candidate) {throw "Output exists. Select a fresh -Version label. $candidate"}
    }
    $flags = @('--locked')
    if ($Offline) { $flags += '--offline' }
    if (-not $PackOnly) {
        cargo build --release --workspace -j 1 @flags
        if ($LASTEXITCODE -ne 0) { throw 'Release build failed.' }
    }
    $meta = cargo metadata --format-version 1 --filter-platform $target @flags | ConvertFrom-Json -AsHashtable -Depth 80
    if ($LASTEXITCODE -ne 0) { throw 'Cargo metadata failed.' }
    $release = Join-Path $meta.target_directory 'release'
    $inputs = @('docs\cli.md','docs\skills\loretrail\SKILL.md','LICENSE','README.md','README.en.md','README.zh-CN.md','README.ja.md','docs\compatibility.md','docs\themes.md','docs\ai.md','docs\ai-review.jpg',
        'docs\architecture-en.svg','docs\architecture-zh-CN.svg','docs\architecture-ja.svg',
        'docs\themes\orbit.json','docs\themes\trail.json','docs\themes\iris.json','docs\themes\shoal.json','docs\themes\ember.json','docs\themes\aurora.json','docs\dashboard.jpg','docs\readers.jpg','docs\themes.jpg','docs\orbit-book.webp','CONTRIBUTING.md','快速开始.txt','docs\架构与路线图.md','docs\验证记录.md','docs\接入与使用.md',
        'THIRD_PARTY\说明.md','THIRD_PARTY\GPUI-APACHE-2.0.txt','THIRD_PARTY\SUPPLEMENTAL-NOTICES.txt')
    foreach ($inputFile in $inputs) {
        if (-not (Test-Path -LiteralPath (Join-Path $root $inputFile) -PathType Leaf)) { throw "Missing handoff file $inputFile" }
    }
    $program = Get-Item -LiteralPath (Join-Path $release 'LoreTrail.exe')
    if ("v$($program.VersionInfo.ProductVersion)" -ne $Version) { throw 'Desktop binary version differs from the package label.' }
    $newVersion = & (Join-Path $release 'loretrail-cli.exe') --version
    if ($LASTEXITCODE -ne 0 -or $newVersion -ne "loretrail-cli $($Version.Substring(1))") { throw 'CLI version differs from the package label.' }
    $cliVersion = & (Join-Path $release 'sessionctl.exe') --version
    if ($LASTEXITCODE -ne 0 -or $cliVersion -ne "sessionctl $($Version.Substring(1))") { throw 'CLI version differs from the package label.' }
    $null = New-Item -ItemType Directory -Path $dir
    foreach ($sub in @('docs','docs\themes','docs\skills\loretrail','THIRD_PARTY','fixtures')) {
        $null = New-Item -ItemType Directory -Path (Join-Path $dir $sub)
    }
    foreach ($exe in @('LoreTrail.exe','sessionctl.exe','loretrail-cli.exe')) {
        Copy-Item -LiteralPath (Join-Path $release $exe) -Destination (Join-Path $dir $exe)
    }
    foreach ($inputFile in $inputs) {
        Copy-Item -LiteralPath (Join-Path $root $inputFile) -Destination (Join-Path $dir $inputFile)
    }
    $fixtureRoot = Join-Path $root 'fixtures\providers'
    # Include only the reviewed, embedded examples. Extra logs never enter the archive.
    $demo = [IO.File]::ReadAllText((Join-Path $root 'crates\session-providers\src\demo.rs'))
    $fixtures = [regex]::Matches($demo,'"(?:codex|claude|dsh|workbuddy)/[a-zA-Z0-9._/-]+\.jsonl"') |
        ForEach-Object { $_.Value.Trim('"') } | Sort-Object -Unique
    if ($fixtures.Count -ne 14) {throw 'Review the fixture manifest before packaging.'}
    foreach ($example in $fixtures) {
        if ($example.Split('/') -contains '..') { throw 'Invalid fixture path.' }
        $file = Get-Item -LiteralPath (Join-Path $fixtureRoot $example)
        if ($file.Attributes -band [IO.FileAttributes]::ReparsePoint) { throw 'Unexpected link in demo files.' }
        $relative = [IO.Path]::GetRelativePath($root,$file.FullName)
        $dest = Join-Path $dir $relative
        $null = [IO.Directory]::CreateDirectory((Split-Path -Parent $dest))
        Copy-Item -LiteralPath $file.FullName -Destination $dest
    }

    $licenses = [Text.StringBuilder]::new()
    $inventory = foreach ($entry in ($meta.packages | Where-Object { $_.source } | Sort-Object name,version)) {
        $crateRoot = Split-Path -Parent $entry.manifest_path
        $notices = @(Get-ChildItem -LiteralPath $crateRoot -File | Where-Object {
            $_.Name -match '^(license|licence|copying|copyright|notice|unlicense)([-._].*)?$' -and $_.Length -lt 512KB
        })
        if ($entry.license_file) {
            $extra = Join-Path $crateRoot $entry.license_file
            if (Test-Path -LiteralPath $extra -PathType Leaf) { $notices += Get-Item -LiteralPath $extra }
        }
        $null = $licenses.AppendLine("===== $($entry.name) $($entry.version)  |  $($entry.license) =====")
        $null = $licenses.AppendLine("https://crates.io/crates/$($entry.name)/$($entry.version)")
        foreach ($file in ($notices | Sort-Object Name -Unique)) {
            if ($file.Attributes -band [IO.FileAttributes]::ReparsePoint) { throw 'Unexpected link in dependency license' }
            $null = $licenses.AppendLine("--- $($file.Name) ---")
            $null = $licenses.AppendLine([IO.File]::ReadAllText($file.FullName))
        }
        [pscustomobject]@{Name=$entry.name; Version=$entry.version; License=$entry.license; Repository=$entry.repository; Notices=$notices.Count}
    }
    $supplement = [IO.File]::ReadAllText((Join-Path $dir 'THIRD_PARTY\SUPPLEMENTAL-NOTICES.txt'))
    foreach ($entry in ($inventory | Where-Object Notices -eq 0)) {
        if (-not $supplement.Contains("$($entry.Name) $($entry.Version)")) {
            throw "Missing supplemental notice for $($entry.Name) $($entry.Version). Review its original license."
        }
    }
    $inventory | Export-Csv -Path (Join-Path $dir 'THIRD_PARTY\依赖清单.tsv') -Delimiter ([char]9) -Encoding utf8BOM
    [IO.File]::WriteAllText((Join-Path $dir 'THIRD_PARTY\依赖许可.txt'),$licenses.ToString(),$utf)
    $null = New-Item -ItemType Directory -Path (Join-Path $cliDir 'docs/skills/loretrail') -Force
    foreach ($item in 'LICENSE','loretrail-cli.exe','docs/cli.md','docs/skills/loretrail/SKILL.md') {
        Copy-Item -LiteralPath (Join-Path $dir $item) -Destination (Join-Path $cliDir $item)
    }
    Copy-Item -LiteralPath (Join-Path $dir 'THIRD_PARTY') -Destination $cliDir -Recurse
    foreach ($folder in @($dir,$cliDir)) {
        $dir = $folder
        $name = Split-Path -Leaf $folder
        $archive = "$folder.zip"
        $sums = Get-ChildItem -LiteralPath $dir -Recurse -File | Sort-Object FullName | ForEach-Object {
            $digest = (Get-FileHash -Algorithm SHA256 -LiteralPath $_.FullName).Hash.ToLowerInvariant()
            $relative = [IO.Path]::GetRelativePath($dir,$_.FullName).Replace('\','/')
            "$digest  $relative"
        }
        [IO.File]::WriteAllLines((Join-Path $dir 'SHA256SUMS.txt'),[string[]]$sums,$utf)
        [IO.Compression.ZipFile]::CreateFromDirectory($dir,$archive,[IO.Compression.CompressionLevel]::Optimal,$true,$utf)
        $hash = (Get-FileHash -Algorithm SHA256 -LiteralPath $archive).Hash.ToLowerInvariant()
        [IO.File]::WriteAllText("$archive.sha256","$hash  $name.zip" + [Environment]::NewLine,$utf)
        [pscustomobject]@{Package=$archive; SHA256=$hash; Bytes=(Get-Item -LiteralPath $archive).Length; Dependencies=$inventory.Count}
    }
}
finally {
    $env:PATH = $oldPath
    $env:CARGO_HOME = $oldCargo
    $env:GPUI_FXC_PATH = $oldFxc
    Pop-Location
}

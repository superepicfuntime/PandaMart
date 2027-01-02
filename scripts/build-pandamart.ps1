<#
.SYNOPSIS
Builds and stages the Windows PandaMart plugin for VISE.
.DESCRIPTION
Creates release/plugins with phonemod.asi, pandamart.ini, phonemod.ini and the
catalog archive, plus a VISE vmod.json at the release root. The source catalog
comes from assets by default; -CatalogDir or PANDAMART_CATALOG can override it.
Existing managed files are refreshed; unrelated release files are left alone.
.PARAMETER TargetDir
Cargo output directory. Defaults to CARGO_TARGET_DIR or the checkout's target.
.PARAMETER ReleaseDir
Staging directory. Defaults to release at the checkout root.
.PARAMETER CatalogDir
Catalog source. Defaults to PANDAMART_CATALOG, then assets, catalog,
src/gameplay/catalog, plugins/catalog or an already staged release/plugins/catalog.
.PARAMETER ArtworkDir
Optional legacy Fandom artwork folder to merge into vehicle IDs.
.PARAMETER SkipBuild
Copies an existing Windows x64 release build without running Cargo.
.EXAMPLE
.\scripts\build-pandamart.ps1 -CatalogDir 'D:\PandaMart release\mods\catalog'
#>
[CmdletBinding()]
param(
    [string]$TargetDir = $env:CARGO_TARGET_DIR,
    [string]$ReleaseDir,
    [string]$CatalogDir = $env:PANDAMART_CATALOG,
    [string]$ArtworkDir,
    [switch]$SkipBuild
)

$ErrorActionPreference = 'Stop'
$repo = (Get-Item -LiteralPath (Join-Path $PSScriptRoot '..')).FullName

function Resolve-Local([string]$Path) {
    $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($Path)
}

function Assert-Directory([string]$Path) {
    if (Test-Path -LiteralPath $Path) {
        $item = Get-Item -LiteralPath $Path -Force
        if (-not $item.PSIsContainer -or ($item.Attributes -band [IO.FileAttributes]::ReparsePoint)) {
            throw "Expected a real directory, not a file or link: $Path"
        }
    } else {
        $parent = Split-Path -Parent $Path
        if ($parent -and $parent -ne $Path) { Assert-Directory $parent }
        New-Item -ItemType Directory -Path $Path | Out-Null
    }
}

function Assert-File([string]$Path) {
    if (-not (Test-Path -LiteralPath $Path -PathType Leaf)) { throw "Missing required file: $Path" }
    $item = Get-Item -LiteralPath $Path -Force
    if ($item.Attributes -band [IO.FileAttributes]::ReparsePoint) { throw "Refusing linked file: $Path" }
    $item
}

function Assert-WritableFile([string]$Path) {
    if (Test-Path -LiteralPath $Path) {
        $item = Get-Item -LiteralPath $Path -Force
        if ($item.PSIsContainer -or ($item.Attributes -band [IO.FileAttributes]::ReparsePoint)) {
            throw "Expected a regular output file, not a directory or link: $Path"
        }
    }
}

function Get-Manifest([string]$Path) {
    $item = Assert-File $Path
    $bytes = [IO.File]::ReadAllBytes($item.FullName)
    if ($bytes.Length -ge 3 -and $bytes[0] -eq 239 -and $bytes[1] -eq 187 -and $bytes[2] -eq 191) { throw 'vmod.json must be UTF-8 without a BOM.' }
    $data = [Text.Encoding]::UTF8.GetString($bytes) | ConvertFrom-Json
    if ($data.schema -cne 'vise.vmod.v1' -or $data.id -cnotmatch '^[a-z0-9]+(-[a-z0-9]+)*$' -or $data.id.Length -gt 64) { throw 'Invalid VISE vmod schema or id.' }
    foreach ($name in 'name', 'author') {
        if ($data.$name -isnot [string] -or $data.$name.Length -lt 1 -or $data.$name.Length -gt 120 -or $data.$name.Trim() -cne $data.$name -or $data.$name -match '[\x00-\x1f\x7f]') { throw "Invalid vmod $name." }
    }
    foreach ($name in 'version', 'min_vise_version') {
        if ($data.$name -isnot [string] -or $data.$name -cnotmatch '^[0-9]{1,8}(\.[0-9]{1,8}){1,3}$') { throw "Invalid vmod $name." }
    }
    if ($data.depends -isnot [array] -or @($data.depends).Count -gt 32) { throw 'Invalid vmod dependencies.' }
    $seen = @{}
    foreach ($id in $data.depends) {
        if ($id -isnot [string] -or $id -cnotmatch '^[a-z0-9]+(-[a-z0-9]+)*$' -or $id.Length -gt 64 -or $id -ceq $data.id -or $seen.ContainsKey($id)) { throw "Invalid vmod dependency: $id" }
        $seen[$id] = $true
    }
    $cargo = Get-Content -Raw -LiteralPath (Join-Path $repo 'Cargo.toml')
    if ($cargo -cnotmatch '(?m)^version\s*=\s*"([^"]+)"' -or $Matches[1] -cne $data.version) { throw 'vmod version differs from the Cargo workspace version.' }
    return $data
}

function Write-Manifest([object]$Source, [string]$Root) {
    $files = [ordered]@{}
    foreach ($file in Get-ChildItem -LiteralPath $Root -Force -Recurse -File | Sort-Object FullName) {
        $relative = $file.FullName.Substring($Root.Length).TrimStart('\', '/').Replace('\', '/')
        if ($relative -ceq 'vmod.json') { continue }
        if ($relative -match '(^|/)\.\.?(/|$)' -or $relative -match '[\x00-\x1f\x7f:*?"<>|]') { throw "Unsafe vmod payload path: $relative" }
        $files[$relative] = (Get-FileHash -LiteralPath $file.FullName -Algorithm SHA256).Hash.ToLowerInvariant()
    }
    if (-not $files.Count) { throw 'A vmod needs at least one payload file.' }
    $document = [ordered]@{
        schema = $Source.schema; id = $Source.id; name = $Source.name; version = $Source.version
        author = $Source.author; min_vise_version = $Source.min_vise_version
        depends = @($Source.depends); files = $files
    }
    $json = (ConvertTo-Json -InputObject $document -Depth 10) + "`n"
    $json = [regex]::Replace($json, '(?s)"depends":\s*\[\s*\]', '"depends": []')
    [IO.File]::WriteAllText((Join-Path $Root 'vmod.json'), $json, (New-Object Text.UTF8Encoding($false)))
}

function Get-Catalog([string]$Path) {
    if (-not $Path) { return }
    $Path = Resolve-Local $Path
    if (-not (Test-Path -LiteralPath $Path -PathType Container)) { return }
    $root = Get-Item -LiteralPath $Path -Force
    if ($root.Attributes -band [IO.FileAttributes]::ReparsePoint) { throw "Refusing linked catalog: $Path" }
    $files = @(Get-ChildItem -LiteralPath $Path -Force -Recurse -File)
    foreach ($file in $files) {
        if ($file.Attributes -band [IO.FileAttributes]::ReparsePoint) { throw "Refusing linked catalog file: $($file.FullName)" }
    }
    foreach ($dir in Get-ChildItem -LiteralPath $Path -Force -Recurse -Directory) {
        if ($dir.Attributes -band [IO.FileAttributes]::ReparsePoint) { throw "Refusing linked catalog directory: $($dir.FullName)" }
    }
    $archive = $files | Where-Object { $_.Name -ceq 'catalog.pak' -and $_.Length -ge 24 }
    if (-not $archive -and -not ($files | Where-Object { $_.Extension -ieq '.png' -and $_.Length -gt 0 })) {
        throw "Catalog has no PNG files or catalog.pak: $Path"
    }
    return $root
}

function Invoke-Packer([string]$Catalog, [string]$Output, [string]$Artwork, [string]$Models) {
    $python = Get-Command python -CommandType Application -ErrorAction SilentlyContinue | Select-Object -First 1
    if (-not $python) { throw 'Python 3 was not found. Install Python to package the catalog.' }
    $packer = Join-Path $PSScriptRoot 'pack-catalog.py'
    [void](Assert-File $packer)
    $arguments = @($packer, '--catalog', $Catalog, '--output', $Output, '--models', $Models, '--prune')
    if ($Artwork) { $arguments += @('--artwork', $Artwork) }
    & $python.Source @arguments
    if ($LASTEXITCODE -ne 0) { throw "PandaMart catalog packing failed with exit code $LASTEXITCODE." }
}

function Invoke-Cargo([string]$Target) {
    $cargo = Get-Command cargo -CommandType Application -ErrorAction SilentlyContinue | Select-Object -First 1
    if (-not $cargo) { throw 'Cargo was not found. Install Rust or use -SkipBuild with an existing Windows x64 build.' }
    Push-Location -LiteralPath $repo
    try {
        & $cargo.Source build --locked --release -p phonemod --target x86_64-pc-windows-msvc --target-dir $Target
        if ($LASTEXITCODE -ne 0) { throw "PandaMart Cargo build failed with exit code $LASTEXITCODE." }
    } finally { Pop-Location }
}

if (-not $TargetDir) { $TargetDir = Join-Path $repo 'target' }
if (-not $ReleaseDir) { $ReleaseDir = Join-Path $repo 'release' }
$TargetDir = Resolve-Local $TargetDir
$ReleaseDir = Resolve-Local $ReleaseDir
$ArtworkDir = if ($ArtworkDir) { Resolve-Local $ArtworkDir } else { $null }
$plugins = Join-Path $ReleaseDir 'plugins'
$stagedCatalog = Join-Path $plugins 'catalog'

$catalog = $null
if ($CatalogDir) {
    $catalog = Get-Catalog $CatalogDir
    if (-not $catalog) { throw "Catalog directory not found: $CatalogDir" }
} else {
    foreach ($candidate in @(
        (Join-Path $repo 'assets'), (Join-Path $repo 'catalog'), (Join-Path $repo 'src\gameplay\catalog'),
        (Join-Path $repo 'plugins\catalog'), $stagedCatalog
    )) {
        $catalog = Get-Catalog $candidate
        if ($catalog) { break }
    }
    if (-not $catalog) {
        throw "PandaMart catalog source not found. Pass -CatalogDir (or set PANDAMART_CATALOG) to assets or a trusted catalog."
    }
}

$pandamartIni = Join-Path $repo 'src\gameplay\pandamart.ini'
$phonemodIni = Join-Path $repo 'src\plugin\phonemod.ini'
$phoneBridge = Join-Path $repo 'src\plugin\pandamart_phone_bridge.luau'
[void](Assert-File $pandamartIni)
[void](Assert-File $phonemodIni)
[void](Assert-File $phoneBridge)
$manifest = Get-Manifest (Join-Path $repo 'vmod.json')

if (-not $SkipBuild) { Invoke-Cargo $TargetDir }
$dll = Join-Path $TargetDir 'x86_64-pc-windows-msvc\release\phonemod.dll'
$dllItem = Assert-File $dll
if ($dllItem.Length -lt 1KB) { throw "PandaMart plugin is unexpectedly small: $dll" }

Assert-Directory $plugins
Assert-Directory $stagedCatalog
Assert-Directory (Join-Path $ReleaseDir 'scripts')
Assert-WritableFile (Join-Path $plugins 'phonemod.asi')
Assert-WritableFile (Join-Path $plugins 'pandamart.ini')
Assert-WritableFile (Join-Path $plugins 'phonemod.ini')
Assert-WritableFile (Join-Path $ReleaseDir 'scripts\pandamart_phone_bridge.luau')
Assert-WritableFile (Join-Path $ReleaseDir 'vmod.json')

$parent = Split-Path -Parent $ReleaseDir
$stage = Join-Path $parent ('.pandamart-release-' + [guid]::NewGuid().ToString('N') + '.part')
New-Item -ItemType Directory -Path $stage | Out-Null
try {
    $stagePlugins = Join-Path $stage 'plugins'
    New-Item -ItemType Directory -Path $stagePlugins | Out-Null
    Copy-Item -LiteralPath $dll -Destination (Join-Path $stagePlugins 'phonemod.asi')
    Copy-Item -LiteralPath $pandamartIni -Destination (Join-Path $stagePlugins 'pandamart.ini')
    Copy-Item -LiteralPath $phonemodIni -Destination (Join-Path $stagePlugins 'phonemod.ini')
    $stageScripts = Join-Path $stage 'scripts'
    New-Item -ItemType Directory -Path $stageScripts | Out-Null
    Copy-Item -LiteralPath $phoneBridge -Destination (Join-Path $stageScripts 'pandamart_phone_bridge.luau')

    Invoke-Packer $catalog.FullName (Join-Path $stagedCatalog 'catalog.pak') $ArtworkDir (Join-Path $repo 'src\gameplay\vehicles.tsv')
    foreach ($name in 'phonemod.asi', 'pandamart.ini', 'phonemod.ini') {
        Copy-Item -LiteralPath (Join-Path $stagePlugins $name) -Destination (Join-Path $plugins $name) -Force
    }
    Copy-Item -LiteralPath (Join-Path $stageScripts 'pandamart_phone_bridge.luau') -Destination (Join-Path $ReleaseDir 'scripts\pandamart_phone_bridge.luau') -Force
    Write-Manifest $manifest $ReleaseDir
} finally {
    if (Test-Path -LiteralPath $stage) { Remove-Item -LiteralPath $stage -Recurse -Force }
}

Write-Host "PandaMart staged in $plugins"

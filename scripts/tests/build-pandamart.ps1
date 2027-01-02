# Offline checks for the Windows PandaMart staging script (no Cargo required).
$ErrorActionPreference = 'Stop'
$temp = [IO.Path]::GetTempPath()
$fixture = Join-Path $temp ('pandamart-package-' + [guid]::NewGuid().ToString('N'))
$script = Join-Path $fixture 'scripts\build-pandamart.ps1'
$target = Join-Path $fixture 'target'
$release = Join-Path $fixture 'release'
$catalog = Join-Path $fixture 'catalog-source'

function Set-FixtureFile([string]$Name, [string]$Content) {
    $path = Join-Path $fixture $Name
    [void][IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName($path))
    [IO.File]::WriteAllText($path, $Content)
}

function Assert-Failure([string]$Pattern, [scriptblock]$Action) {
    try { & $Action } catch {
        if ($_.Exception.Message -notmatch $Pattern) { throw }
        return
    }
    throw "Expected failure: $Pattern"
}

try {
    [void][IO.Directory]::CreateDirectory((Split-Path -Parent $script))
    Copy-Item -LiteralPath (Join-Path $PSScriptRoot '..\build-pandamart.ps1') -Destination $script
    Copy-Item -LiteralPath (Join-Path $PSScriptRoot '..\pack-catalog.py') -Destination (Join-Path $fixture 'scripts\pack-catalog.py')
    $manifest = '{"schema":"vise.vmod.v1","id":"pandamart","name":"PandaMart","version":"9.0.0","author":"Leering, SuperEpicFuntime","min_vise_version":"0.9.8","depends":[]}'
    Set-FixtureFile 'Cargo.toml' "[workspace.package]`nversion = `"9.0.0`""
    Set-FixtureFile 'vmod.json' $manifest
    Set-FixtureFile 'src/gameplay/pandamart.ini' 'new pandamart settings'
    Set-FixtureFile 'src/plugin/phonemod.ini' 'new phonemod settings'
    Set-FixtureFile 'src/plugin/pandamart_phone_bridge.luau' 'phone bridge'
    Set-FixtureFile 'src/gameplay/vehicles.tsv' "0x51957fdf`tastron`n0x12345678`tother"
    Set-FixtureFile 'target/x86_64-pc-windows-msvc/release/phonemod.dll' ('plugin' * 300)
    Set-FixtureFile 'catalog-source/vehicles/51957fdf.png' 'first picture'
    Set-FixtureFile 'catalog-source/vehicles/12345678.png' 'original picture'
    Set-FixtureFile 'catalog-source/buildings/nested/home.png' 'second picture'
    Set-FixtureFile 'assets/vehicles/51957fdf.png' 'offline artwork'
    Set-FixtureFile 'assets/fandom-credits.tsv' 'offline credits'
    Set-FixtureFile 'assets/originals.tsv' "key`tmodel`tstatus`tfile`n0x12345678`tother`toriginal`tvehicles/12345678.png"
    Set-FixtureFile 'release/plugins/phonemod.ini' 'old settings'
    Set-FixtureFile 'release/plugins/user.ini' 'keep user file'
    Set-FixtureFile 'release/plugins/catalog/user.txt' 'keep user file'

    & $script -TargetDir $target -ReleaseDir $release -CatalogDir $catalog -SkipBuild
    $plugins = Join-Path $release 'plugins'
    if ([IO.File]::ReadAllText((Join-Path $plugins 'phonemod.asi')) -ne ('plugin' * 300)) { throw 'Wrong plugin output.' }
    if ([IO.File]::ReadAllText((Join-Path $plugins 'pandamart.ini')) -ne 'new pandamart settings') { throw 'Missing pandamart.ini.' }
    if ([IO.File]::ReadAllText((Join-Path $plugins 'phonemod.ini')) -ne 'new phonemod settings') { throw 'Settings were not refreshed.' }
    if ([IO.File]::ReadAllText((Join-Path $release 'scripts\pandamart_phone_bridge.luau')) -ne 'phone bridge') { throw 'Phone bridge was not staged.' }
    if ([IO.File]::ReadAllText((Join-Path $plugins 'user.ini')) -ne 'keep user file') { throw 'Unrelated file was changed.' }
    $pak = Join-Path $plugins 'catalog\catalog.pak'
    if (-not (Test-Path $pak) -or [Text.Encoding]::ASCII.GetString([IO.File]::ReadAllBytes($pak)[0..7]) -cne 'PMCAT001') { throw 'Catalog archive was not staged.' }
    if (Test-Path (Join-Path $plugins 'catalog\vehicles\51957fdf.png')) { throw 'Packaged loose vehicle was not pruned.' }
    if (Test-Path (Join-Path $plugins 'catalog\fandom-credits.tsv')) { throw 'Credits were left loose outside the archive.' }
    if (Test-Path (Join-Path $plugins 'catalog\originals.tsv')) { throw 'Originals report was left loose outside the archive.' }
    if ([IO.File]::ReadAllText((Join-Path $fixture 'assets\vehicles\51957fdf.png')) -ne 'offline artwork') { throw 'Source artwork was changed.' }
    if ([IO.File]::ReadAllText((Join-Path $plugins 'catalog\user.txt')) -ne 'keep user file') { throw 'Unrelated catalog file was changed.' }
    $vmod = Join-Path $release 'vmod.json'
    $data = Get-Content -Raw -LiteralPath $vmod | ConvertFrom-Json
    if ($data.schema -cne 'vise.vmod.v1' -or $data.version -cne '9.0.0' -or $data.min_vise_version -cne '0.9.8' -or @($data.depends).Count -ne 0) { throw 'Wrong VISE metadata.' }
    $payload = @(Get-ChildItem -LiteralPath $release -Recurse -File | Where-Object { $_.FullName -cne $vmod })
    if (@($data.files.PSObject.Properties).Count -ne $payload.Count) { throw 'Wrong VISE payload count.' }
    foreach ($file in $payload) {
        $relative = $file.FullName.Substring($release.Length).TrimStart('\', '/').Replace('\', '/')
        if ($data.files.$relative -cne (Get-FileHash -LiteralPath $file.FullName -Algorithm SHA256).Hash.ToLowerInvariant()) { throw "Wrong VISE hash: $relative" }
    }

    Set-FixtureFile 'catalog-source/vehicles/51957fdf.png' 'replacement picture'
    & $script -TargetDir $target -ReleaseDir $release -SkipBuild
    if (-not (Test-Path $pak)) { throw 'Default did not reuse the staged archive.' }
    & $script -TargetDir $target -ReleaseDir $release -CatalogDir $catalog -SkipBuild
    if (-not (Test-Path $pak)) { throw 'Catalog was not refreshed.' }
    $data = Get-Content -Raw -LiteralPath $vmod | ConvertFrom-Json
    if ($data.files.'plugins/catalog/catalog.pak' -cne (Get-FileHash -LiteralPath $pak -Algorithm SHA256).Hash.ToLowerInvariant()) { throw 'VISE archive hash was not refreshed.' }
    & $script -TargetDir $target -CatalogDir $catalog -SkipBuild
    if (-not (Test-Path -LiteralPath (Join-Path $plugins 'phonemod.asi'))) { throw 'Default release directory was not used.' }

    Set-FixtureFile 'empty/readme.txt' 'not a picture'
    Assert-Failure 'Catalog has no PNG files' { & $script -TargetDir $target -ReleaseDir $release -CatalogDir (Join-Path $fixture 'empty') -SkipBuild }
    Assert-Failure 'Catalog directory not found' { & $script -TargetDir $target -ReleaseDir $release -CatalogDir (Join-Path $fixture 'missing') -SkipBuild }
    Assert-Failure 'Missing required file' { & $script -TargetDir (Join-Path $fixture 'missing') -ReleaseDir $release -CatalogDir $catalog -SkipBuild }
    Set-FixtureFile 'vmod.json' ($manifest -replace '9\.0\.0', '9.0.1')
    Assert-Failure 'vmod version differs from' { & $script -TargetDir $target -ReleaseDir $release -CatalogDir $catalog -SkipBuild }
    Set-FixtureFile 'vmod.json' $manifest

    $oldCatalog = $env:PANDAMART_CATALOG
    try {
        $env:PANDAMART_CATALOG = $catalog
        & $script -TargetDir $target -ReleaseDir $release -SkipBuild
        $env:PANDAMART_CATALOG = $null
        $other = Join-Path $fixture 'other-release'
        & $script -TargetDir $target -ReleaseDir $other -SkipBuild
        if (-not (Test-Path (Join-Path $other 'plugins\catalog\catalog.pak'))) { throw 'Assets were not used as the default catalog source.' }
    } finally {
        $env:PANDAMART_CATALOG = $oldCatalog
    }
    Write-Host 'PandaMart release packaging checks passed.'
} finally {
    if ((Test-Path -LiteralPath $fixture) -and (Resolve-Path -LiteralPath $fixture).ProviderPath -eq $fixture -and
        $fixture.StartsWith($temp, [StringComparison]::OrdinalIgnoreCase)) {
        Remove-Item -LiteralPath $fixture -Recurse -Force
    }
}

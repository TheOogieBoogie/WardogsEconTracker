<#
.SYNOPSIS
    Bumps the version, runs tests & frontend build, commits, tags, and pushes a GitHub release.

.EXAMPLE
    .\scripts\release.ps1 -Bump patch
    .\scripts\release.ps1 -Bump minor
    .\scripts\release.ps1 -Version 0.2.0
#>
[CmdletBinding()]
param(
    [ValidateSet("patch", "minor", "major")]
    [string]$Bump = "patch",

    [string]$Version = "",

    [switch]$SkipChecks,

    [switch]$DryRun
)

$ErrorActionPreference = "Stop"

$repoRoot = Split-Path -Parent $PSScriptRoot
Push-Location $repoRoot

try {
    $pkgPath = Join-Path $repoRoot "package.json"
    $tauriConfPath = Join-Path $repoRoot "src-tauri\tauri.conf.json"
    $cargoPath = Join-Path $repoRoot "src-tauri\Cargo.toml"

    # Read current version from package.json
    $pkgRaw = Get-Content -Path $pkgPath -Raw -Encoding UTF8
    $pkgObj = $pkgRaw | ConvertFrom-Json
    $currentVersion = [string]$pkgObj.version

    if (-not $Version) {
        if ($currentVersion -notmatch '^(\d+)\.(\d+)\.(\d+)$') {
            throw "Current version '$currentVersion' in package.json is not valid semver (X.Y.Z)."
        }
        $major = [int]$Matches[1]
        $minor = [int]$Matches[2]
        $patch = [int]$Matches[3]

        switch ($Bump) {
            "major" { $major++; $minor = 0; $patch = 0 }
            "minor" { $minor++; $patch = 0 }
            "patch" { $patch++ }
        }
        $Version = "$major.$minor.$patch"
    }

    if ($Version -notmatch '^\d+\.\d+\.\d+$') {
        throw "Target version '$Version' must be semver (X.Y.Z)."
    }

    $tag = "v$Version"
    Write-Host "Releasing WardogsEconTracker: $currentVersion -> $Version (tag $tag)" -ForegroundColor Cyan

    # Ensure tag doesn't already exist
    $existingTag = git tag -l $tag
    if ($existingTag) {
        throw "Git tag '$tag' already exists."
    }

    # Update package.json
    $pkgUpdated = [regex]::Replace(
        $pkgRaw,
        '("version"\s*:\s*")[^"]+(")',
        "`${1}$Version`${2}",
        1
    )

    # Update src-tauri/tauri.conf.json
    $tauriRaw = Get-Content -Path $tauriConfPath -Raw -Encoding UTF8
    $tauriUpdated = [regex]::Replace(
        $tauriRaw,
        '("version"\s*:\s*")[^"]+(")',
        "`${1}$Version`${2}",
        1
    )

    # Update src-tauri/Cargo.toml (package version only)
    $cargoRaw = Get-Content -Path $cargoPath -Raw -Encoding UTF8
    $cargoUpdated = [regex]::Replace(
        $cargoRaw,
        '(?m)^version\s*=\s*"[^"]+"',
        "version = `"$Version`"",
        1
    )

    if ($DryRun) {
        Write-Host "[DryRun] Would update package.json, src-tauri/tauri.conf.json, src-tauri/Cargo.toml to $Version" -ForegroundColor Yellow
        Write-Host "[DryRun] Would run cargo test, npm.cmd run build, git commit, git tag $tag, and git push origin main $tag" -ForegroundColor Yellow
        return
    }

    $utf8NoBom = New-Object System.Text.UTF8Encoding($false)
    [System.IO.File]::WriteAllText($pkgPath, $pkgUpdated, $utf8NoBom)
    [System.IO.File]::WriteAllText($tauriConfPath, $tauriUpdated, $utf8NoBom)
    [System.IO.File]::WriteAllText($cargoPath, $cargoUpdated, $utf8NoBom)

    if (-not $SkipChecks) {
        Write-Host "Running Rust tests..." -ForegroundColor Cyan
        cargo test --manifest-path src-tauri/Cargo.toml
        if ($LASTEXITCODE -ne 0) {
            throw "cargo test failed with exit code $LASTEXITCODE"
        }

        Write-Host "Running frontend build..." -ForegroundColor Cyan
        npm.cmd run build
        if ($LASTEXITCODE -ne 0) {
            throw "npm.cmd run build failed with exit code $LASTEXITCODE"
        }
    }

    Write-Host "Committing and tagging $tag..." -ForegroundColor Cyan
    git add package.json src-tauri/tauri.conf.json src-tauri/Cargo.toml src-tauri/Cargo.lock
    git commit -m "Release $tag"
    if ($LASTEXITCODE -ne 0) {
        throw "git commit failed with exit code $LASTEXITCODE"
    }

    git tag $tag
    if ($LASTEXITCODE -ne 0) {
        throw "git tag failed with exit code $LASTEXITCODE"
    }

    Write-Host "Pushing main and $tag to origin..." -ForegroundColor Cyan
    git push origin main
    if ($LASTEXITCODE -ne 0) {
        throw "git push origin main failed with exit code $LASTEXITCODE"
    }

    git push origin $tag
    if ($LASTEXITCODE -ne 0) {
        throw "git push origin $tag failed with exit code $LASTEXITCODE"
    }

    Write-Host ""
    Write-Host "Release $tag pushed! GitHub Actions is building the signed installer and updater manifest." -ForegroundColor Green
    Write-Host "Track progress: https://github.com/TheOogieBoogie/WardogsEconTracker/actions" -ForegroundColor Green
}
finally {
    Pop-Location
}

[CmdletBinding()]
param(
    [Parameter(Mandatory)]
    [string]$Version,

    [Parameter(Mandatory)]
    [string]$Tag,

    [Parameter(Mandatory)]
    [string]$Repository,

    [Parameter(Mandatory)]
    [string]$InstallerPath,

    [Parameter(Mandatory)]
    [string]$PortablePath,

    [Parameter(Mandatory)]
    [string]$OutputPath,

    [string]$PublishedAt = (Get-Date).ToUniversalTime().ToString("yyyy-MM-ddTHH:mm:ssZ")
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

if (-not (Test-Path -LiteralPath $InstallerPath -PathType Leaf)) {
    throw "Installer asset not found: $InstallerPath"
}
if (-not (Test-Path -LiteralPath $PortablePath -PathType Leaf)) {
    throw "Portable asset not found: $PortablePath"
}

$installerItem = Get-Item -LiteralPath $InstallerPath
$portableItem = Get-Item -LiteralPath $PortablePath

$installerHash = (Get-FileHash -Algorithm SHA256 -LiteralPath $installerItem.FullName).Hash.ToLowerInvariant()
$portableHash = (Get-FileHash -Algorithm SHA256 -LiteralPath $portableItem.FullName).Hash.ToLowerInvariant()

$prerelease = $Version -match '-'
$downloadBase = "https://github.com/$Repository/releases/download/$Tag"

$manifest = [ordered]@{
    version      = $Version
    prerelease   = $prerelease
    release_url  = "https://github.com/$Repository/releases/tag/$Tag"
    published_at = $PublishedAt
    installer    = [ordered]@{
        name   = $installerItem.Name
        url    = "$downloadBase/$($installerItem.Name)"
        sha256 = $installerHash
    }
    portable     = [ordered]@{
        name   = $portableItem.Name
        url    = "$downloadBase/$($portableItem.Name)"
        sha256 = $portableHash
    }
}

$outputDir = Split-Path -Parent $OutputPath
if ($outputDir -and -not (Test-Path -LiteralPath $outputDir)) {
    New-Item -ItemType Directory -Path $outputDir -Force | Out-Null
}

$resolvedOutput = if ([System.IO.Path]::IsPathRooted($OutputPath)) {
    $OutputPath
} else {
    Join-Path (Get-Location).Path $OutputPath
}

$json = $manifest | ConvertTo-Json -Depth 4
[System.IO.File]::WriteAllText($resolvedOutput, "$json`n", [System.Text.UTF8Encoding]::new($false))

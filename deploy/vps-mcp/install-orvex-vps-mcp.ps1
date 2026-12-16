param(
    [Parameter(Mandatory = $true)]
    [ValidatePattern('^[^@\s]+@[^@\s]+$')]
    [string]$RemoteHost,

    [Parameter()]
    [string]$SshKeyPath = (Join-Path $env:USERPROFILE '.ssh\id_ed25519')
)

$ErrorActionPreference = 'Stop'
$InstallDir = $PSScriptRoot
$Archive = Join-Path $InstallDir 'orvex-vps-mcp-ol9-aarch64.tar.gz'
$Checksum = Join-Path $InstallDir 'orvex-vps-mcp-ol9-aarch64.tar.gz.sha256'
$RemoteScript = Join-Path $InstallDir 'install-orvex-vps-mcp-remote.sh'

foreach ($Path in @($Archive, $Checksum, $RemoteScript, $SshKeyPath)) {
    if (-not (Test-Path -LiteralPath $Path -PathType Leaf)) {
        throw "Required file not found: $Path"
    }
}

foreach ($Command in @('ssh', 'scp')) {
    if (-not (Get-Command $Command -ErrorAction SilentlyContinue)) {
        throw "OpenSSH command '$Command' was not found in PATH."
    }
}

$ExpectedHash = ((Get-Content -LiteralPath $Checksum -Raw).Trim() -split '\s+')[0].ToLowerInvariant()
$ActualHash = (Get-FileHash -LiteralPath $Archive -Algorithm SHA256).Hash.ToLowerInvariant()
if ($ExpectedHash -ne $ActualHash) {
    throw "SHA256 mismatch. Expected $ExpectedHash but got $ActualHash"
}
Write-Host "Archive SHA256 verified: $ActualHash" -ForegroundColor Green

$SshOptions = @(
    '-i', $SshKeyPath,
    '-o', 'IdentitiesOnly=yes',
    '-o', 'BatchMode=yes',
    '-o', 'ConnectTimeout=10'
)

Write-Host "Copying verified installer files to $RemoteHost..."
& scp @SshOptions $Archive $Checksum $RemoteScript "$($RemoteHost):/tmp/"
if ($LASTEXITCODE -ne 0) {
    throw "SCP failed with exit code $LASTEXITCODE"
}

Write-Host 'Installing the ORVEX VPS MCP Gateway and root Executor...'
& ssh @SshOptions $RemoteHost 'bash /tmp/install-orvex-vps-mcp-remote.sh'
if ($LASTEXITCODE -ne 0) {
    throw "Remote installation failed with exit code $LASTEXITCODE"
}

Write-Host 'Gateway and root Executor installation plus local health check succeeded.' -ForegroundColor Green
Write-Host 'The OpenAI tunnel client and credentials are not installed by this script.'

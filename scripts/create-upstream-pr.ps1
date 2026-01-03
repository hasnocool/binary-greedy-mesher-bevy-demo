[CmdletBinding()]
param(
    [string]$DotEnvPath = 'C:\Users\hasno\Desktop\github-token.env',
    [string]$UpstreamOwner = 'JonahPlusPlus',
    [string]$UpstreamRepo = 'bevy_atmosphere',
    [string]$BaseBranch = 'master',
    [string]$Head = 'hasnocool:bevy-0.17.3-port',
    [string]$Title = 'Port to Bevy 0.17',
    [string]$Body = 'Ports bevy_atmosphere to Bevy 0.17 (API + render pipeline updates) and fixes shader/material bind group handling.'
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

. (Join-Path $PSScriptRoot '_github.ps1')

$token = Get-GitHubTokenFromDotEnv -DotEnvPath $DotEnvPath
$headers = New-GitHubAuthHeaders -Token $token

$uri = "https://api.github.com/repos/$UpstreamOwner/$UpstreamRepo/pulls"

$payload = @{
    title = $Title
    head  = $Head
    base  = $BaseBranch
    body  = $Body
} | ConvertTo-Json

try {
    $pr = Invoke-RestMethod -Method Post -Headers $headers -Uri $uri -Body $payload
    Write-Output ("PR created: {0}" -f $pr.html_url)
    exit 0
} catch {
    $resp = $_.Exception.Response
    if ($resp -and $resp.StatusCode.Value__ -eq 422) {
        # Might already exist. Query open PRs for this head.
        $existingUri = "https://api.github.com/repos/$UpstreamOwner/$UpstreamRepo/pulls?state=open&head=$Head"
        $existing = Invoke-RestMethod -Headers $headers -Uri $existingUri
        if ($existing -and $existing.Count -gt 0) {
            Write-Output ("PR already exists: {0}" -f $existing[0].html_url)
            exit 0
        }
    }

    throw
}

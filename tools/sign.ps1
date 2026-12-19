# Production signing only. The certificate must already exist in CurrentUser\My.
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$FilePath,
    [switch]$VerifyOnly
)
$ErrorActionPreference = 'Stop'
$thumb = $env:MD_CONVERTERS_CERT_SHA1
if ($thumb -notmatch '^[A-Fa-f0-9]{40}$') {
    throw 'Set MD_CONVERTERS_CERT_SHA1 to the exact certificate thumbprint.'
}
$file = Get-Item -LiteralPath $FilePath
if ($file.PSIsContainer -or $file.Extension -ne '.exe' -or
    ($file.Attributes -band [IO.FileAttributes]::ReparsePoint)) {
    throw 'Expected a regular executable.'
}
$kits = Join-Path ${env:ProgramFiles(x86)} 'Windows Kits\10\bin'
$tools = Get-ChildItem -LiteralPath $kits -Directory |
    Where-Object { $_.Name -match '^10\.0\.\d+\.\d+$' } |
    Sort-Object { [version]$_.Name } -Descending |
    ForEach-Object { Join-Path $_.FullName 'x64\signtool.exe' } |
    Where-Object { Test-Path -LiteralPath $_ -PathType Leaf }
$tool = $tools | Select-Object -First 1
if (!$tool) { throw 'Install Windows SDK SignTool for x64.' }
$sdk = Get-AuthenticodeSignature -LiteralPath $tool
if ($sdk.Status -ne 'Valid' -or $sdk.SignerCertificate.Subject -notlike 'CN=Microsoft Corporation,*') {
    throw 'Untrusted Windows SDK SignTool.'
}
if (!$VerifyOnly) {
    $timestamp = [uri]$env:MD_CONVERTERS_TIMESTAMP_URL
    if (!$timestamp -or !$timestamp.IsAbsoluteUri -or $timestamp.Scheme -ne 'https' -or
        $timestamp.UserInfo -or $timestamp.Fragment) {
        throw 'Set MD_CONVERTERS_TIMESTAMP_URL to an HTTPS RFC 3161 endpoint.'
    }
    $cert = Get-Item -LiteralPath "Cert:\CurrentUser\My\$thumb"
    $eku = $cert.Extensions | Where-Object { $_.Oid.Value -eq '2.5.29.37' }
    $now = Get-Date
    if (!$cert.HasPrivateKey -or $cert.NotBefore -gt $now -or $cert.NotAfter -le $now -or
        $eku.EnhancedKeyUsages.Value -notcontains '1.3.6.1.5.5.7.3.3' -or
        !$cert.Verify()) {
        throw 'Expected a valid trusted code signing certificate with a private key.'
    }
    if ((Get-AuthenticodeSignature -LiteralPath $file.FullName).Status -ne 'NotSigned') {
        throw 'Refusing to replace an existing signature. Build a fresh executable.'
    }
    & $tool sign /s My /sha1 $thumb /fd SHA256 /tr $timestamp.AbsoluteUri /td SHA256 $file.FullName
    if ($LASTEXITCODE -ne 0) { throw 'Signing or timestamping failed.' }
}
& $tool verify /pa /all /tw $file.FullName
if ($LASTEXITCODE -ne 0) { throw 'SignTool verification failed.' }
$signature = Get-AuthenticodeSignature -LiteralPath $file.FullName
if ($signature.Status -ne 'Valid' -or $signature.SignerCertificate.Thumbprint -ne $thumb -or
    !$signature.TimeStamperCertificate) {
    throw 'Wrong publisher, invalid trust chain or missing timestamp.'
}

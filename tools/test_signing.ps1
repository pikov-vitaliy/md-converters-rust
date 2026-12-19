# PowerShell 7. A throwaway identity for local integrity tests only.
# No certificate is imported. The release tree remains read-only.
[CmdletBinding()]
param([Parameter(Mandatory)][string[]]$FilePath)
#Requires -Version 7.3
$ErrorActionPreference = 'Stop'
$kits = Join-Path ${env:ProgramFiles(x86)} 'Windows Kits\10\bin'
$tool = Get-ChildItem -LiteralPath $kits -Directory |
    Where-Object { $_.Name -match '^10\.0\.\d+\.\d+$' } |
    Sort-Object { [version]$_.Name } -Descending |
    ForEach-Object { Join-Path $_.FullName 'x64\signtool.exe' } |
    Where-Object { Test-Path -LiteralPath $_ -PathType Leaf } |
    Select-Object -First 1
if (!$tool) { throw 'SignTool is required.' }
$signature = Get-AuthenticodeSignature -LiteralPath $tool
if ($signature.Status -ne 'Valid' -or $signature.SignerCertificate.Subject -notlike 'CN=Microsoft Corporation,*') {
    throw 'Untrusted SignTool.'
}
$oldThumb = $env:MD_CONVERTERS_CERT_SHA1
$dir = [IO.Directory]::CreateTempSubdirectory('md-sign-').FullName
$key = [Security.Cryptography.RSA]::Create(2048)
$pfx = Join-Path $dir 'throwaway.pfx'
$copy = Join-Path $dir 'copy.exe'
$changed = Join-Path $dir 'changed.exe'
try {
    $request = [Security.Cryptography.X509Certificates.CertificateRequest]::new(
        'CN=Local disposable test only', $key, [Security.Cryptography.HashAlgorithmName]::SHA256,
        [Security.Cryptography.RSASignaturePadding]::Pkcs1)
    $oids = [Security.Cryptography.OidCollection]::new()
    [void]$oids.Add([Security.Cryptography.Oid]::new('1.3.6.1.5.5.7.3.3'))
    $request.CertificateExtensions.Add(
        [Security.Cryptography.X509Certificates.X509EnhancedKeyUsageExtension]::new($oids, $true))
    $now = [DateTimeOffset]::UtcNow
    $cert = $request.CreateSelfSigned($now.AddMinutes(-1), $now.AddMinutes(15))
    $env:MD_CONVERTERS_CERT_SHA1 = $cert.Thumbprint
    [IO.File]::WriteAllBytes($pfx, $cert.Export([Security.Cryptography.X509Certificates.X509ContentType]::Pfx))
    foreach ($inputName in $FilePath) {
        $file = Get-Item -LiteralPath $inputName
        $original = (Get-FileHash -LiteralPath $file.FullName).Hash
        if ((Get-AuthenticodeSignature -LiteralPath $file.FullName).Status -ne 'NotSigned') {
            throw 'Only use unsigned inputs.'
        }
        [IO.File]::Copy($file.FullName, $copy, $false)
        & $tool sign /q /fd SHA256 /f $pfx $copy
        if ($LASTEXITCODE) { throw 'Could not sign the test copy.' }
        $test = Get-AuthenticodeSignature -LiteralPath $copy
        if ($test.SignerCertificate.Thumbprint -ne $cert.Thumbprint -or
            $test.Status -notin 'UnknownError','NotTrusted') { throw "Unexpected trust status $($test.Status)" }
        # Establish the trust failure independently of timestamp requirements.
        $chain = [Security.Cryptography.X509Certificates.X509Chain]::new()
        try {
            $chain.ChainPolicy.DisableCertificateDownloads = $true
            $chain.ChainPolicy.RevocationMode = 'NoCheck'
            if ($chain.Build($test.SignerCertificate) -or
                $chain.ChainStatus.Count -ne 1 -or $chain.ChainStatus[0].Status -ne 'UntrustedRoot') {
                throw 'Expected an untrusted, otherwise valid temporary signer.'
            }
        } finally { $chain.Dispose() }
        & $tool verify /pa /all $copy *> $null
        if ($LASTEXITCODE -ne 1) { throw 'SignTool must reject the untrusted signer even without /tw.' }
        $bytes = [IO.File]::ReadAllBytes($copy)
        $pe = [BitConverter]::ToInt32($bytes, 60)
        $security = $pe + 24 + 112 + 8 * 4
        $offset = [BitConverter]::ToInt32($bytes, $security)
        $size = [BitConverter]::ToInt32($bytes, $offset)
        $cms = [Security.Cryptography.Pkcs.SignedCms]::new()
        $cms.Decode([byte[]]$bytes[($offset+8)..($offset+$size-1)])
        $cms.CheckSignature($true)
        if ($cms.SignerInfos.Count -ne 1 -or
            $cms.SignerInfos[0].DigestAlgorithm.Value -ne '2.16.840.1.101.3.4.2.1') {
            throw 'Expected a single SHA-256 signature.'
        }
        $rejected = $false
        try {
            & "$PSScriptRoot\sign.ps1" -FilePath $copy -VerifyOnly *> $null
        } catch {
            if ($_.Exception.Message -notmatch 'SignTool verification failed|Wrong publisher') { throw }
            $rejected = $true
        }
        if (!$rejected) { throw 'Production verification accepted the test certificate.' }
        # Change the signed image, leaving its PE and certificate headers intact.
        $bytes[2048] = $bytes[2048] -bxor 1
        [IO.File]::WriteAllBytes($changed, $bytes)
        if ((Get-AuthenticodeSignature -LiteralPath $changed).Status -ne 'HashMismatch') {
            throw 'Modified image did not yield HashMismatch.'
        }
        if ($original -ne (Get-FileHash -LiteralPath $file.FullName).Hash) { throw 'Input changed.' }
        Remove-Item -LiteralPath $copy,$changed -Force
        Write-Output "PASS $($file.Name) $original CMS SHA256, UntrustedRoot confirmed, rejected with and without /tw, changed image rejected, input unchanged."
    }
} finally {
    $env:MD_CONVERTERS_CERT_SHA1 = $oldThumb
    if ($cert) { $cert.Dispose() }
    $key.Dispose()
    foreach ($f in $pfx,$copy,$changed) {
        if (Test-Path -LiteralPath $f -PathType Leaf) { Remove-Item -LiteralPath $f -Force }
    }
    [IO.Directory]::Delete($dir, $false)
}

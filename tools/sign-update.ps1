# Run in PowerShell 7 on the Windows release machine. No vault or Android key is used.
[CmdletBinding(DefaultParameterSetName='Sign')]
param(
    [Parameter(Mandatory, ParameterSetName='Init')][switch] $Initialize,
    [Parameter(Mandatory, ParameterSetName='Sign')][string] $Folder
)
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$public = Join-Path $root 'core/src/update-key.txt'
$name = 'Velin.Release.v1'
$store = [Security.Cryptography.CngProvider]::MicrosoftSoftwareKeyStorageProvider
$exists = [Security.Cryptography.CngKey]::Exists($name, $store)
if ($Initialize) {
    if (Test-Path -LiteralPath $public) { throw 'Refusing to overwrite the pinned public key.' }
    if (!$exists) {
        $options = [Security.Cryptography.CngKeyCreationParameters]::new()
        $options.Provider = $store
        $options.ExportPolicy = [Security.Cryptography.CngExportPolicies]::None
        $options.KeyUsage = [Security.Cryptography.CngKeyUsages]::Signing
        $options.Parameters.Add([Security.Cryptography.CngProperty]::new(
            'Length', [BitConverter]::GetBytes([int]3072), [Security.Cryptography.CngPropertyOptions]::None))
        [Security.Cryptography.CngKey]::Create([Security.Cryptography.CngAlgorithm]::Rsa, $name, $options).Dispose()
    }
} elseif (!$exists) {
    throw 'Missing release signing key for this Windows user.'
}
$key = [Security.Cryptography.CngKey]::Open($name, $store)
$rsa = [Security.Cryptography.RSACng]::new($key)
try {
    $params = $rsa.ExportParameters($false)
    if ($rsa.KeySize -ne 3072 -or [Convert]::ToBase64String($params.Exponent) -cne 'AQAB') { throw 'Unexpected public key.' }
    $modulus = [Convert]::ToBase64String($params.Modulus)
    if ($Initialize) {
        [IO.File]::WriteAllText($public, $modulus + "`n", [Text.Encoding]::ASCII)
        return
    }
    if ([IO.File]::ReadAllText($public).Trim() -cne $modulus) { throw 'Release key mismatch.' }
    $cargo = [IO.File]::ReadAllText((Join-Path $root 'core/Cargo.toml'))
    if ($cargo -cnotmatch '(?m)^version = "(\d+\.\d+\.\d+)"\r?$') { throw 'Missing version.' }
    $version = $Matches[1]
    $folderPath = (Resolve-Path -LiteralPath $Folder).Path
    $lines = foreach ($asset in 'Velin-Setup-x64.exe', 'Velin-Android.apk', 'Velin-macOS-universal.dmg') {
        $path = Join-Path $folderPath $asset
        $size = (Get-Item -LiteralPath $path).Length
        if ($size -le 0 -or $size -gt 64MB) { throw "Invalid size for $asset" }
        $hash = (Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash.ToLowerInvariant()
        "$hash  $asset"
    }
    $checksums = ($lines -join "`n") + "`n"
    $message = [Text.Encoding]::ASCII.GetBytes("Velin update v1`nv$version`n$checksums")
    $sha = [Security.Cryptography.HashAlgorithmName]::SHA256
    $padding = [Security.Cryptography.RSASignaturePadding]::Pss
    $signature = $rsa.SignData($message, $sha, $padding)
    if (!$rsa.VerifyData($message, $signature, $sha, $padding)) { throw 'Signature verification failed.' }
    [IO.File]::WriteAllText((Join-Path $folderPath 'SHA256SUMS.txt'), $checksums, [Text.Encoding]::ASCII)
    [IO.File]::WriteAllBytes((Join-Path $folderPath 'Velin-Update.sig'), $signature)
    "Signed v$version"
} finally {
    $rsa.Dispose()
    $key.Dispose()
}

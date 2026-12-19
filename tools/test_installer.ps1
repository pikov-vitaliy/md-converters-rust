#requires -Version 7.0
# Compile the release script with disposable destinations. Never run a release installer here.
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$Iscc,
    [Parameter(Mandatory)][string]$PayloadDir,
    [Parameter(Mandatory)][string]$WorkDir,
    [string]$PreviousPayloadDir
)
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$id = [guid]::NewGuid().ToString('N')
$root = Join-Path ([IO.Path]::GetFullPath($WorkDir)) $id
$app = Join-Path $root 'LocalAppData\Programs\MD Converters Desktop'
$exe = Join-Path $app 'md-converters-rust.exe'
$uninstall = Join-Path $app 'unins000.exe'
$key = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\MDConvertersDesktop.Test.${id}_is1"
$linksKey = "HKCU:\Software\MDConvertersDesktop.Test.$id"
$name = 'MD Converters Desktop'
# WScript.Shell.CreateShortcut loses non-ANSI characters in profile paths.
$shell = New-Object -ComObject Shell.Application
$originals = @{}
$quiet = '/VERYSILENT /SUPPRESSMSGBOXES /NORESTART'
$events = [Collections.Generic.List[object]]::new()

function Assert-Condition([bool]$Condition, [string]$Message) {
    if (!$Condition) { throw $Message }
}

function New-Installer([string]$Source, [string]$Label) {
    $sourceDir = (Get-Item -LiteralPath $Source).FullName
    $version = (Get-Item -LiteralPath "$sourceDir\md-converters-rust.exe").VersionInfo.ProductVersion
    Assert-Condition ($version -match '^\d+\.\d+\.\d+$') "Unexpected product version: $version"
    & $Iscc /Q /NI "/DAppVersion=$version" "/DPayloadDir=$sourceDir" "/DInstallerTestRoot=$root" "/O$root" "/F$Label" "$PSScriptRoot\installer.iss"
    Assert-Condition ($LASTEXITCODE -eq 0) "ISCC failed with exit code $LASTEXITCODE"
    return @{ Setup = "$root\$Label.exe"; Version = $version; Source = $sourceDir }
}

function Invoke-SetupStep([string]$File, [string]$Step, [string]$Options) {
    $log = "$root\$Step.log"
    $process = Start-Process -WindowStyle Hidden -Wait -PassThru -FilePath $File `
        -ArgumentList "$quiet $Options /LOG=`"$log`""
    Assert-Condition ($process.ExitCode -eq 0) "$Step failed. See $log"
    $lines = Get-Content -LiteralPath $log -Raw
    Assert-Condition ($lines.Contains('Administrative install mode: No')) "$Step requested elevation"
    Assert-Condition ($lines.Contains('Install mode root key: HKEY_CURRENT_USER')) "$Step used the wrong registry hive"
    Assert-Condition (!$lines.Contains('Could not update shortcut:')) "Shortcut update failed. See $log"
}

function Assert-Shortcuts([string]$Folder, [string]$Expected) {
    $dir = "$root\$Folder"
    $created = @(Get-ChildItem -LiteralPath $dir -Filter '*.lnk' | Where-Object { !$originals.ContainsKey($_.FullName) })
    if ($Expected) {
        Assert-Condition ($created.Count -eq 1 -and $created[0].Name -eq "$Expected.lnk") "Unexpected shortcut in $dir"
        $shortcut = $shell.Namespace($dir).ParseName($created[0].Name).GetLink
        Assert-Condition ($shortcut.Path -eq $exe -and $shortcut.WorkingDirectory -eq $app) "Invalid link in $dir"
    } else {
        Assert-Condition ($created.Count -eq 0) "Unexpected shortcut in $dir"
    }
}

function Assert-Originals {
    foreach ($path in $originals.Keys) {
        Assert-Condition ((Get-FileHash -LiteralPath $path).Hash -eq $originals[$path]) "Changed user file: $path"
    }
}

function Install-AndCheck($Build, $Step, $Options, $Language, $Start, $Desktop) {
    Invoke-SetupStep $Build.Setup $Step "/SP- $Options"
    $entry = Get-ItemProperty -LiteralPath $key
    Assert-Condition ($entry.DisplayVersion -eq $Build.Version) "Wrong installed version in $Step"
    Assert-Condition ($entry.'Inno Setup: Language' -eq $Language) "Wrong language in $Step"
    Assert-Condition ($entry.InstallLocation.TrimEnd('\') -eq $app) "Wrong install location in $Step"
    Assert-Condition ($entry.UninstallString.Trim('"') -eq $uninstall) "Wrong uninstaller in $Step"
    foreach ($file in Get-ChildItem -LiteralPath $Build.Source -Recurse -File) {
        $path = Join-Path $app ([IO.Path]::GetRelativePath($Build.Source, $file.FullName))
        Assert-Condition ((Get-FileHash -LiteralPath $path).Hash -eq (Get-FileHash -LiteralPath $file.FullName).Hash) "Content mismatch: $path"
    }
    Assert-Shortcuts Programs $Start
    Assert-Shortcuts Desktop $Desktop
    Assert-Originals
    $events.Add(@{ Step = $Step; Version = $entry.DisplayVersion; Language = $Language; Start = $Start; Desktop = $Desktop; ExeSHA256 = (Get-FileHash -LiteralPath $exe).Hash })
    Write-Host "PASS $Step ($($entry.DisplayVersion))"
}

function Set-PersonalLink([string]$Path) {
    [IO.File]::Copy("$app\My notes.lnk", $Path, $true)
    $originals[$Path] = (Get-FileHash -LiteralPath $Path).Hash
}

$oldTemp, $oldTmp = $env:TEMP, $env:TMP
Assert-Condition (!(Test-Path -LiteralPath $root) -and !(Test-Path -LiteralPath $key) -and !(Test-Path -LiteralPath $linksKey)) 'Test location is already in use'
try {
    foreach ($subdir in 'Temp','Programs','Desktop','LocalAppData\Listok') {
        [void][IO.Directory]::CreateDirectory("$root\$subdir")
    }
    $env:TMP = $env:TEMP = "$root\Temp"
    Write-Host "Installer test logs in $root"
    $current = New-Installer $PayloadDir 'current'
    $first = if ($PreviousPayloadDir) { New-Installer $PreviousPayloadDir 'previous' } else { $current }
    Install-AndCheck $first '01-defaults' '' 'english' $name ''

    foreach ($file in "$app\Notes.md", "$app\licenses\My notes.md", "$root\LocalAppData\Listok\Preferences") {
        [IO.File]::WriteAllText($file, "Test document $id")
        $originals[$file] = (Get-FileHash -LiteralPath $file).Hash
    }
    [IO.File]::Copy("$root\Programs\$name.lnk", "$app\My notes.lnk")
    $personal = $shell.Namespace($app).ParseName('My notes.lnk').GetLink
    $personal.Path = "$app\Notes.md"
    $personal.Description = 'My notes'
    $personal.Save()
    Assert-Condition ($shell.Namespace($app).ParseName('My notes.lnk').GetLink.Path -eq "$app\Notes.md") 'Invalid test shortcut'
    $originals["$app\My notes.lnk"] = (Get-FileHash -LiteralPath "$app\My notes.lnk").Hash
    Install-AndCheck $current '02-desktop' '/LANG=russian /TASKS=desktopicon' 'russian' '' $name
    Install-AndCheck $current '03-neither' '/MERGETASKS=!startmenu,!desktopicon' 'russian' '' ''

    Set-PersonalLink "$root\Programs\$name.lnk"
    Set-PersonalLink "$root\Desktop\$name.lnk"
    Install-AndCheck $current '04-both' '/LANG=english /TASKS=startmenu,desktopicon' 'english' "$name (2)" "$name (2)"
    Install-AndCheck $current '05-repair' '' 'english' "$name (2)" "$name (2)"
    Set-PersonalLink "$root\Desktop\$name (2).lnk"
    Install-AndCheck $current '06-replaced' '' 'english' "$name (2)" "$name (3)"
    Set-PersonalLink "$root\Programs\$name (2).lnk"
    Invoke-SetupStep $uninstall '07-uninstall' ''
    Assert-Originals
    Assert-Shortcuts Programs ''
    Assert-Shortcuts Desktop ''
    Assert-Condition (!(Test-Path -LiteralPath $key) -and !(Test-Path -LiteralPath $linksKey)) 'Registry data left behind'
    foreach ($file in Get-ChildItem -LiteralPath $app -Recurse -File -Force) {
        Assert-Condition ($originals.ContainsKey($file.FullName)) "Unexpected file after uninstall: $($file.Name)"
    }
    $events.Add(@{ Step = '07-uninstall'; PreservedFiles = $originals.Count; RegistryRemoved = $true })
    $events | ConvertTo-Json | Set-Content -LiteralPath "$root\results.json" -Encoding utf8
    Write-Host 'PASS 07-uninstall'
} finally {
    try {
        if ((Test-Path -LiteralPath $key) -and (Test-Path -LiteralPath $uninstall)) {
            Invoke-SetupStep $uninstall 'cleanup' ''
        }
    } finally {
        $env:TEMP, $env:TMP = $oldTemp, $oldTmp
    }
}

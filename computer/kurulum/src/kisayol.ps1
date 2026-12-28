$ErrorActionPreference = 'Stop'
$shell = New-Object -ComObject WScript.Shell
foreach ($place in 'Desktop', 'Programs') {
    $folder = [Environment]::GetFolderPath($place)
    $link = $shell.CreateShortcut((Join-Path $folder 'Tahta ekranı.lnk'))
    $link.TargetPath = $env:TP_PROGRAM
    $link.WorkingDirectory = Split-Path -Parent $env:TP_PROGRAM
    $link.Description = 'Sınıf tahtalarını izler ve yönetir'
    $link.Save()
}

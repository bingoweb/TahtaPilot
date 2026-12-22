# Runs on a Windows board as SYSTEM, through the lab: tells what the board is.
# The same `TP:` lines `who.sh` writes on a Pardus board.
$ErrorActionPreference = 'SilentlyContinue'
$system = Get-CimInstance -ClassName Win32_ComputerSystem
$bios = Get-CimInstance -ClassName Win32_BIOS
"TP:model $($system.Model)"
"TP:serial $($bios.SerialNumber)"
$route = Get-NetRoute -DestinationPrefix '0.0.0.0/0' | Sort-Object -Property RouteMetric | Select-Object -First 1
$address = $null
if ($route) {
    $address = Get-NetIPAddress -InterfaceIndex $route.InterfaceIndex -AddressFamily IPv4 |
        Where-Object { $_.IPAddress -notlike '169.254.*' } | Select-Object -First 1 -ExpandProperty IPAddress
}
"TP:address $address"
exit 0

[Console]::OutputEncoding = [Text.UTF8Encoding]::new($false)
$ErrorActionPreference = 'Stop'
$items = @(foreach ($d in Get-Disk | Sort-Object Number) {
    $r = $null
    try { $r = $d | Get-StorageReliabilityCounter } catch {}
    $letters = @($d | Get-Partition -ErrorAction SilentlyContinue | Where-Object DriveLetter | ForEach-Object { "$($_.DriveLetter):" })
    [ordered]@{
        id = $d.Number
        model = $d.FriendlyName
        bus = [string]$d.BusType
        firmware = $d.FirmwareVersion
        health = [string]$d.HealthStatus
        size = $d.Size
        volumes = $letters -join '  '
        temp = $r.Temperature
        wear = $r.Wear
        hours = $r.PowerOnHours
        reads = $r.ReadErrorsUncorrected
        writes = $r.WriteErrorsUncorrected
    }
})
ConvertTo-Json -InputObject $items -Compress

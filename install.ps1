# Installs or updates the simulator on Windows. In PowerShell:
#   irm https://raw.githubusercontent.com/dusty-schmidt/solar-system-sim/main/install.ps1 | iex
# It puts one file, solar-system-sim.exe, into a folder of its own and makes sure that typing its name in a terminal finds it.
& { # Inside a block, so that no names or settings stay behind in the terminal it is run from.
    $ErrorActionPreference = 'Stop'
    $ProgressPreference = 'SilentlyContinue' # the progress bar makes downloads much slower
    $from = if ($env:SOLAR_SIM_FROM) { $env:SOLAR_SIM_FROM } else { 'https://github.com/dusty-schmidt/solar-system-sim/releases/latest/download' } # tests use another place
    $folder = Join-Path $env:LOCALAPPDATA 'Programs\solar-system-sim'
    $new = Join-Path ([IO.Path]::GetTempPath()) "solar-system-sim-$PID"

    if (Get-Process solar-system-sim -ErrorAction SilentlyContinue) { throw 'The simulator is running. Stop it with Ctrl+C in its window, then try again.' }
    try {
        New-Item -ItemType Directory -Force $new, $folder | Out-Null
        Write-Host 'Downloading solar-system-sim-windows.zip'
        Invoke-WebRequest "$from/solar-system-sim-windows.zip" -OutFile "$new\download.zip" -UseBasicParsing
        Expand-Archive "$new\download.zip" $new
        Move-Item -Force "$new\solar-system-sim.exe" $folder
    } finally {
        Remove-Item -Recurse -Force $new -ErrorAction SilentlyContinue
    }

    # For terminals opened from now on, and for this one.
    $path = [Environment]::GetEnvironmentVariable('Path', 'User')
    if (($path -split ';') -notcontains $folder) { [Environment]::SetEnvironmentVariable('Path', "$folder;$path", 'User') }
    if (($env:Path -split ';') -notcontains $folder) { $env:Path = "$folder;$env:Path" }
    Write-Host "Installed: $folder\solar-system-sim.exe"
    Write-Host 'Start it with: solar-system-sim'
}

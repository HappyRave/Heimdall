# Fetches the sample map data for the round 4 lab page: one minimap view of OSM tiles
# and the OSM ways around the same public spot (Place Flagey, Brussels), fetched once.
$ErrorActionPreference = 'Stop'
$out = Join-Path $PSScriptRoot 'lab-data'
if (Test-Path $out) { Remove-Item -Recurse -Force $out }
New-Item -ItemType Directory -Force (Join-Path $out 'tiles') | Out-Null
$ua = 'PolestarTray/0.1 (Windows tray app)'
$lat = 50.8270; $lon = 4.3718

# Tiles: zoom 17 drawn at 128 px, 308 x 220 view, same maths as src/lib/map-tiles.ts.
$z = 17; $size = 128; $W = 308; $H = 220
$n = [math]::Pow(2, $z) * $size; $rad = $lat * [math]::PI / 180
$cx = ($lon + 180) / 360 * $n; $cy = (1 - [math]::Log([math]::Tan($rad) + 1 / [math]::Cos($rad)) / [math]::PI) / 2 * $n
$ox = $cx - $W / 2; $oy = $cy - $H / 2
for ($ty = [math]::Floor($oy / $size); $ty -le [math]::Floor(($oy + $H - 1) / $size); $ty++) {
    for ($tx = [math]::Floor($ox / $size); $tx -le [math]::Floor(($ox + $W - 1) / $size); $tx++) {
        Invoke-WebRequest -Uri "https://tile.openstreetmap.org/$z/$tx/$ty.png" -UserAgent $ua -UseBasicParsing -OutFile (Join-Path $out "tiles\$tx-$ty.png")
    }
}

# Ways in a box a bit larger than the view (about 1.5 m per px at this zoom and latitude).
$dLat = 0.0022; $dLon = 0.0036
$bbox = '{0},{1},{2},{3}' -f ($lat - $dLat), ($lon - $dLon), ($lat + $dLat), ($lon + $dLon)
$query = "[out:json][timeout:25];(way[highway]($bbox);way[building]($bbox);way[leisure~`"park|garden`"]($bbox);way[landuse~`"grass|park|recreation_ground`"]($bbox);way[natural=water]($bbox);way[waterway]($bbox);relation[natural=water]($bbox);relation[leisure~`"park|garden`"]($bbox););out geom;"
Invoke-WebRequest -Uri 'https://overpass-api.de/api/interpreter' -Method Post -Body @{ data = $query } -UserAgent $ua -UseBasicParsing -OutFile (Join-Path $out 'osm.json')
Get-ChildItem $out -Recurse -File | Measure-Object Length -Sum | ForEach-Object { "{0} files, {1:N0} KB" -f $_.Count, ($_.Sum / 1KB) }

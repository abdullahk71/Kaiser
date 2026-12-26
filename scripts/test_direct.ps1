# How many songs does our stream request get, and how fast?
#
#   powershell -ExecutionPolicy Bypass -File scripts\test_direct.ps1
#   powershell -ExecutionPolicy Bypass -File scripts\test_direct.ps1 -Count 30
#
# Every song here starts the program afresh, as a new visitor. Google turns a
# network away that brings too many of those, so keep the count small.
param(
    [int]$Count = 15
)

$root = Split-Path $PSScriptRoot -Parent
Set-Location $root
[Console]::OutputEncoding = [Text.Encoding]::UTF8

cargo build -q -p kaiser-cli
if ($LASTEXITCODE -ne 0) { exit 1 }
$cli = Join-Path $root "target\debug\kaiser.exe"

$queries = "arijit singh", "the weeknd", "ap dhillon", "taylor swift", "lofi hindi",
    "punjabi hits", "eminem", "kishore kumar", "bts", "anuv jain",
    "atif aslam", "drake", "shreya ghoshal", "coldplay", "diljit dosanjh", "billie eilish"
$songs = foreach ($query in $queries) {
    $found = & $cli --json search songs $query | Out-String | ConvertFrom-Json
    $found.items | Where-Object { $_.available }
}
$songs = @($songs | Sort-Object video_id -Unique | Get-Random -Count $Count)
if ($songs.Count -eq 0) {
    Write-Host "No songs found. Is the internet working?"
    exit 1
}

$times = @()
$failed = 0
$number = 0
foreach ($song in $songs) {
    $number++
    Start-Sleep -Seconds 3
    $watch = [Diagnostics.Stopwatch]::StartNew()
    # "--" because some video ids start with a dash.
    $output = & $cli url -- $song.video_id 2>&1 | ForEach-Object { "$_" }
    $ok = $LASTEXITCODE -eq 0
    $seconds = $watch.Elapsed.TotalSeconds
    $name = "{0} - {1}" -f $song.title, $song.artists[0].name
    if ($ok) {
        $times += $seconds
        "{0,3}/{1}  OK    {2,5:N1} s  {3}" -f $number, $songs.Count, $seconds, $name
    } else {
        $failed++
        "{0,3}/{1}  FAIL  {2,5:N1} s  {3}  [{4}]" -f $number, $songs.Count, $seconds, $name, $song.video_id
        "          $($output | Select-Object -Last 1)"
    }
}

""
"Worked: $($times.Count) of $($songs.Count), failed: $failed"
if ($times.Count -gt 0) {
    $sorted = @($times | Sort-Object)
    "Usual time: {0:N1} s, slowest: {1:N1} s" -f $sorted[[int][Math]::Floor($sorted.Count / 2)], $sorted[-1]
    "(Each song here starts the program afresh; the app is quicker.)"
}

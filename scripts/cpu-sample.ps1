param([string]$RootName = 'supercharge-app', [int]$Seconds = 40, [int]$Step = 2)
$n = [Environment]::ProcessorCount
function Tree {
  $all = Get-CimInstance Win32_Process | Select-Object ProcessId, ParentProcessId, Name
  $roots = $all | Where-Object { $_.Name -like "$RootName*" }
  $ids = @($roots.ProcessId)
  do {
    $added = $all | Where-Object { $ids -contains $_.ParentProcessId -and $ids -notcontains $_.ProcessId }
    $ids += @($added.ProcessId)
  } while ($added)
  $all | Where-Object { $ids -contains $_.ProcessId }
}
$tree = Tree
if (-not $tree) { "no $RootName running"; exit 1 }
$prev = @{}
foreach ($p in $tree) { $g = Get-Process -Id $p.ProcessId -ErrorAction SilentlyContinue; if ($g) { $prev[$p.ProcessId] = $g.TotalProcessorTime.TotalSeconds } }
$rows = @()
for ($t = $Step; $t -le $Seconds; $t += $Step) {
  Start-Sleep -Seconds $Step
  $sum = 0; $parts = @()
  foreach ($p in (Tree)) {
    $g = Get-Process -Id $p.ProcessId -ErrorAction SilentlyContinue
    if (-not $g) { continue }
    $now = $g.TotalProcessorTime.TotalSeconds
    $was = if ($prev.ContainsKey($p.ProcessId)) { $prev[$p.ProcessId] } else { $now }
    $pct = ($now - $was) / $Step / $n * 100
    $prev[$p.ProcessId] = $now
    $sum += $pct
    if ($pct -ge 0.5) { $parts += ('{0}:{1}={2:N1}' -f $p.Name, $p.ProcessId, $pct) }
  }
  $rows += ('t={0,3}s total={1,5:N1}%  {2}' -f $t, $sum, ($parts -join ' '))
}
$rows

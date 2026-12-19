# Helper for run-a750-seeo.cmd: turns an upscaler mode and an output resolution into
#   <value for LARP_UPSCALER_SCALE>|<scale>|<texture mip bias>|<render width>|<render height>
# The render size is larp's own rule (crates/larp-core/src/upscale.rs): each side
# output * scale to the nearest 16 pixels, capped at 4096 pixels a side.
# The mip bias is log2(scale), Intel's recommendation for XeSS.
param([string]$Mode = 'performance', [string]$Resolution = '1920x1080')
$ErrorActionPreference = 'Stop'
$inv = [Globalization.CultureInfo]::InvariantCulture
$modes = [ordered]@{
    'native'            = @('native', 1.0)
    'ultra-quality'     = @('ultra quality', 0.77)
    'quality'           = @('quality', (2.0 / 3.0))
    'balanced'          = @('balanced', 0.58)
    'performance'       = @('performance', 0.5)
    'ultra-performance' = @('ultra performance', (1.0 / 3.0))
}
$key = $Mode.Trim().ToLowerInvariant().Replace(' ', '-')
if ($modes.Contains($key)) {
    $envValue = $modes[$key][0]; $scale = [double]$modes[$key][1]
} else {
    $scale = [double]::Parse($Mode, $inv)
    if ($scale -lt 0.33 -or $scale -gt 1.0) { throw "scale $Mode is outside 0.33..1" }
    $envValue = $scale.ToString('0.###', $inv)
}
$parts = $Resolution.ToLowerInvariant().Split('x')
if ($parts.Count -ne 2) { throw "resolution $Resolution is not WIDTHxHEIGHT" }
$w = [int]$parts[0]; $h = [int]$parts[1]
$lit = [math]::Min($scale, 4096.0 / [math]::Max($w, $h))
function Get-Side([int]$out) { [int]([math]::Max(1, [math]::Min([math]::Floor($out * $lit / 16 + 0.5), [math]::Floor($out / 16))) * 16) }
$bias = [math]::Round([math]::Log($scale, 2), 3)
'{0}|{1}|{2}|{3}|{4}' -f $envValue, $scale.ToString('0.###', $inv), $bias.ToString('0.###', $inv), (Get-Side $w), (Get-Side $h)

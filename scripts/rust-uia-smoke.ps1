# Read-only Windows PowerShell 5.1 check. Use the already running, non-scripted
# candidate. Return focus to the open page during DelaySeconds. No desktop search.
# -FirstAudioItem is the zero-based first visible item, not the focused item.
# -RadioAvailable means the player has a radio owner, even if muted.
# -ExpectedFocus takes an AutomationId. -ExpectedValue takes exact HUD ItemStatus.
[CmdletBinding(DefaultParameterSetName='Live')]
param(
    [Parameter(Mandatory,ParameterSetName='Offline')][switch]$SelfTest,
    [Parameter(Mandatory,ParameterSetName='Live')][ValidateRange(1,2147483647)][int]$PlayerId,
    [Parameter(Mandatory,ParameterSetName='Live')][string]$Executable,
    [Parameter(Mandatory,ParameterSetName='Live')][ValidateSet('Camera','Audio','Settings','Graphics')][string]$Page,
    [Parameter(Mandatory,ParameterSetName='Live')][ValidateSet('en','cs')][string]$Language,
    [Parameter(ParameterSetName='Live')][ValidateRange(0,60)][int]$DelaySeconds = 5,
    [Parameter(ParameterSetName='Live')][ValidateRange(0,15)][int]$FirstAudioItem = 0,
    [Parameter(ParameterSetName='Live')][switch]$RadioAvailable,
    [Parameter(ParameterSetName='Live')][string]$ExpectedFocus,
    [Parameter(ParameterSetName='Live')][string]$ExpectedValue
)
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

function Get-PageSpec($Panel, $Locale, $First, $Radio, $Names) {
    # Entries are in the provider's navigation order, independent of localization.
    # Each entry gives id suffix, expected patterns, English and Czech labels.
    $prefix = 'sop.Settings.0.'
    switch ($Panel) {
        Camera {
            $prefix = 'sop.Camera.0.'
            $lines = @(
                '0|Range|Field of view|Zorné pole'
                '1|Range|Look sensitivity|Citlivost rozhlížení'
                '2|Choice|Walking camera|Kamera při chůzi'
            )
        }
        Settings {
            $lines = @(
                '0|Choice|Camera view|Pohled kamery'
                '1|Button|First-person controls|Ovládání z první osoby'
                '2|Button|Graphics|Grafika'
                '3|Toggle|Minimap|Minimapa'
                '4|Choice|Tunnels|Tunely'
                '5|Choice|Car handling|Jízdní model'
                '6|Toggle|Crash slow motion|Zpomalení při nehodě'
            )
            # Touch and statistics are independently conditional in the native host.
            if ($Names -ccontains 'Driving' -or $Names -ccontains 'Řízení') {
                $lines += '7|Choice|Driving|Řízení'
            }
            if ($Names -ccontains 'Anonymous statistics' -or $Names -ccontains 'Anonymní statistiky') {
                $lines += "$($lines.Count)|Toggle|Anonymous statistics|Anonymní statistiky"
            }
        }
        Graphics {
            $prefix = 'sop.Settings.1.'
            $lines = @(
                '0|Button|Graphics|Grafika'
                '1|Toggle|Glow round bright lights|Záře kolem jasných světel'
                '2|Choice|AO (shade in corners and under cars)|AO (shade in corners and under cars)'
                '3|Choice|Wet streets|Mokré ulice'
                '4|Choice|Water|Voda'
                '5|Toggle|Motion blur when driving|Rozmazání pohybem při jízdě'
            )
        }
        Audio {
            $prefix = 'sop.Audio.'
            $lines = @(
                '0.0|Toggle|SOUND|Zvuk'
                'volume.engine|Range|ENGINE|Motor'
                'volume.tyres|Range|TYRES|Pneumatiky'
                'volume.city|Range|CITY|Město a ptáci'
                'volume.weather|Range|WEATHER|Déšť a vítr'
                'volume.traffic|Range|TRAFFIC|Doprava kolem vás'
                'volume.horns|Range|HORNS|Klaksony a sirény'
                '0.7|Toggle|NOISE CANCELLATION|Potlačení hluku'
            )
            if ($Radio) {
                $lines += '0.8|Toggle|CAR RADIO|Rádio v autě','volume.radio|Range|RADIO VOLUME|Hlasitost rádia'
            }
            $lines += 'volume.trams|Range|TRAMS|Tramvaje','volume.bangs|Range|BANGS|Výstřely, výbuchy a nárazy'
            if ($Radio) {
                $lines += '0.12|Choice|NEW CARS|Stanice v novém autě'
                foreach ($station in 'ČRo Wave','Radio Beat','Hitrádio Osmdesátka','Hitrádio Devadesátka','Oldies Rádio','Kiss','Evropa 2','Čas Rock','ČRo Vltava','Radio Paradise') {
                    $lines += "0.$($lines.Count)|Toggle|$station|$station"
                }
            }
            if ($First + 8 -gt $lines.Count) { throw 'Audio window exceeds the available mixer items. Check -RadioAvailable and -FirstAudioItem.' }
            $lines = $lines[$First..($First + 7)]
        }
    }
    foreach ($line in $lines) {
        $suffix,$kind,$en,$cs = $line.Split('|')
        [pscustomobject]@{ Id=$prefix+$suffix; Kind=$kind; Name=if ($Locale -eq 'cs') {$cs} else {$en} }
    }
}

function Assert-Page($Rows, $Panel, $Locale, $First, $Radio, $Focus, $Reading) {
    if (!$Rows.Count) { throw "No sop.* UIA children. Keep the non-scripted player focused on $Panel and check the UIA hook." }
    $spec = @(Get-PageSpec $Panel $Locale $First $Radio $Rows.Name)
    if ($Rows.Count -ne $spec.Count) { throw "Expected $($spec.Count) $Panel children, found $($Rows.Count) [$($Rows.Id -join ', ')]" }
    $roles = @{Range='Slider'; Toggle='CheckBox'; Choice='Button'; Button='Button'}
    $patterns = @{Range='RangeValue'; Toggle='Toggle'; Choice='Invoke,Value'; Button='Invoke'}
    for ($i=0; $i -lt $spec.Count; $i++) {
        $s=$spec[$i]; $r=$Rows[$i]
        $id=$s.Id
        foreach ($prop in 'Id','Name','Role','Patterns') {
            $expected = switch ($prop) {
                Id {$id}
                Name {$s.Name}
                Role {$roles[$s.Kind]}
                Patterns {$patterns[$s.Kind]}
            }
            if ($r.$prop -cne $expected) { throw "$Panel row $i $prop expected '$expected', found '$($r.$prop)' ($id)" }
        }
        if (!$r.Focusable -or $r.Offscreen) { throw "$id must be visible and keyboard focusable" }
        if ($Panel -in 'Camera','Audio' -and !$r.Enabled) { throw "$id unexpectedly disabled" }
        switch ($s.Kind) {
            Range {
                $min,$max,$step = if ($id -eq 'sop.Camera.0.0') {45,80,1} elseif ($Panel -eq 'Camera') {25,200,5} else {0,200,5}
                $unit = if ($step -eq 5) {'%'} elseif ($Locale -eq 'cs') {'stupňů'} else {'degrees'}
                $v=$r.Value
                if ($r.Min -ne $min -or $r.Max -ne $max -or $r.Step -ne $step -or $r.Large -ne (4*$step) -or $r.ReadOnly -or
                    !($v -ge $min -and $v -le $max) -or (($v-$min)%$step) -ne 0 -or $r.Status -cne "$v $unit") {
                    throw "$id expected writable $min..$max step $step, page $(4*$step), matching '$unit' reading. Got $($r | ConvertTo-Json -Compress)"
                }
            }
            Toggle {
                $labels = if ($Panel -eq 'Audio') {
                    if ($Locale -eq 'cs') {'Vypnuto','Zapnuto'} else {'OFF','ON'}
                } elseif ($Locale -eq 'cs') {'Vypnutý','Zapnutý'} else {'Off','On'}
                if ($r.Value -notin 0,1 -or $r.Status -cne $labels[$r.Value]) { throw "$id toggle $($r.Value) disagrees with '$($r.Status)'" }
            }
            Choice {
                if (!$r.ReadOnly -or !$r.Value -or $r.Value -cne $r.Status) { throw "$id selected value '$($r.Value)' disagrees with '$($r.Status)'" }
                if ($Panel -eq 'Audio') {
                    $distribution = if ($Locale -eq 'cs') {'Stejná šance','Dle posluchačů'} else {'EQUAL CHANCE','BY AUDIENCE'}
                    if ($r.Value -cnotin $distribution) { throw "$id unexpected station distribution '$($r.Value)'" }
                }
                if ($Panel -eq 'Camera') {
                    $options = if ($Locale -eq 'cs') {'Podle nastavení zařízení','Mírné pohupování','Bez pohupování'} else {'Use device setting','Gentle movement','Keep steady'}
                    if ($r.Value -cnotin $options) { throw "$id unexpected walking camera selection '$($r.Value)'" }
                }
            }
        }
    }
    $active = @($Rows | Where-Object Focused)
    if ($active.Count -ne 1) { throw "Expected one focused $Panel control, found $($active.Count)" }
    if ($Focus -and $active[0].Id -cne $Focus) { throw "Expected focus '$Focus', found '$($active[0].Id)'" }
    if ($Reading -and $active[0].Status -cne $Reading) { throw "Expected '$Reading', found '$($active[0].Status)' on $($active[0].Id)" }
}

function Read-PlayerRows($Root, $OwnerId) {
    $children = $Root.FindAll([System.Windows.Automation.TreeScope]::Children, [System.Windows.Automation.Condition]::TrueCondition)
    foreach ($child in $children) {
        $c=$child.Current
        if ($c.ProcessId -ne $OwnerId) { throw 'UIA child process mismatch' }
        if ($c.AutomationId -cnotlike 'sop.*') { continue }
        $row = [ordered]@{
            Id=$c.AutomationId; Name=$c.Name; Role=$c.ControlType.ProgrammaticName.Replace('ControlType.','')
            Focused=$c.HasKeyboardFocus; Focusable=$c.IsKeyboardFocusable; Enabled=$c.IsEnabled
            Offscreen=$c.IsOffscreen; Status=$c.ItemStatus
        }
        $found = foreach ($key in 'Invoke','Value','RangeValue','Toggle') {
            $type = "System.Windows.Automation.$($key)Pattern" -as [type]
            $pattern = $null
            if ($child.TryGetCurrentPattern($type::Pattern, [ref]$pattern)) {
                $key
                if ($key -eq 'Invoke') { continue }
                $info = $pattern.Current
                if ($key -eq 'Toggle') { $row.Value=[int]$info.ToggleState; continue }
                $row.Value=$info.Value; $row.ReadOnly=$info.IsReadOnly
                if ($key -eq 'RangeValue') {
                    $row.Min=$info.Minimum; $row.Max=$info.Maximum; $row.Step=$info.SmallChange; $row.Large=$info.LargeChange
                }
            }
        }
        $row.Patterns=$found -join ','
        [pscustomobject]$row
    }
}

if ($PSCmdlet.ParameterSetName -eq 'Offline') {
    $fixture = @(
        [pscustomobject]@{Id='sop.Camera.0.0';Name='Zorné pole';Role='Slider';Patterns='RangeValue';Value=55;Status='55 stupňů';Min=45;Max=80;Step=1;Large=4;ReadOnly=$false}
        [pscustomobject]@{Id='sop.Camera.0.1';Name='Citlivost rozhlížení';Role='Slider';Patterns='RangeValue';Value=100;Status='100 %';Min=25;Max=200;Step=5;Large=20;ReadOnly=$false}
        [pscustomobject]@{Id='sop.Camera.0.2';Name='Kamera při chůzi';Role='Button';Patterns='Invoke,Value';Value='Bez pohupování';Status='Bez pohupování';ReadOnly=$true}
    )
    foreach ($row in $fixture) {
        $row | Add-Member -NotePropertyMembers @{Focusable=$true;Focused=($row.Id -eq 'sop.Camera.0.2');Enabled=$true;Offscreen=$false}
    }
    Assert-Page $fixture Camera cs 0 $false 'sop.Camera.0.2' 'Bez pohupování'
    foreach ($bad in @{Step=5},@{Name='Motor'},@{Patterns=''},@{Focused=$true},@{Role='Button'}) {
        $property=@($bad.Keys)[0]; $old=$fixture[0].$property; $fixture[0].$property=$bad[$property]
        $rejected=$false
        try { Assert-Page $fixture Camera cs 0 $false '' '' } catch { $rejected=$true }
        if (!$rejected) { throw "Fixture failed to reject $property" }
        $fixture[0].$property=$old
    }
    $audio = @(Get-PageSpec Audio cs 2 $false @())
    $radio = @(Get-PageSpec Audio en 5 $true @())
    if ($audio[-1].Id -cne 'sop.Audio.volume.bangs' -or $audio[-1].Name -cne 'Výstřely, výbuchy a nárazy' -or
        $radio[4].Id -cne 'sop.Audio.volume.radio' -or $radio[-1].Id -cne 'sop.Audio.0.12' -or $radio[-1].Kind -ne 'Choice') {
        throw 'Scrolled audio fixture failed'
    }
    'Offline fixtures passed'
    return
}

if ($Page -ne 'Audio' -and ($RadioAvailable -or $FirstAudioItem)) { throw 'Mixer options require -Page Audio' }
$file=Get-Item -LiteralPath $Executable
if ($file.Name -ine 'sop-native.exe' -or $file.PSIsContainer) { throw 'Expected the frozen sop-native.exe path' }
$player=[System.Diagnostics.Process]::GetProcessById($PlayerId)
try {
    # Retain this process handle through inspection and recheck after the focus delay.
    $null=$player.Handle
    if ($player.MainModule.FileName -ine $file.FullName) { throw "PID $PlayerId does not match $($file.FullName)" }
    Start-Sleep -Seconds $DelaySeconds
    $player.Refresh()
    if ($player.HasExited -or $player.MainModule.FileName -ine $file.FullName) { throw "Candidate PID $PlayerId changed or exited" }
    $hwnd=$player.MainWindowHandle
    if ($hwnd -eq [IntPtr]::Zero) { throw "PID $PlayerId has no main window" }
    Add-Type -AssemblyName UIAutomationClient,UIAutomationTypes
    $root=[System.Windows.Automation.AutomationElement]::FromHandle($hwnd)
    if ($root.Current.ProcessId -ne $PlayerId) { throw 'UIA root process mismatch' }
    $rows=@(Read-PlayerRows $root $PlayerId)
    $player.Refresh()
    if ($player.HasExited -or $player.MainWindowHandle -ne $hwnd) { throw 'Candidate exited or changed windows during inspection' }
    Assert-Page $rows $Page $Language $FirstAudioItem $RadioAvailable $ExpectedFocus $ExpectedValue
    [pscustomobject]@{PlayerId=$PlayerId; Executable=$file.FullName; Page=$Page; Language=$Language; Controls=$rows} | ConvertTo-Json -Depth 4
} finally {
    $player.Dispose()
}

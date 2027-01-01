# What a screen reader would see of one window. One command in each line, one JSON answer.
#   list H | press H NAME | write H NAME TEXT | focus H NAME
# Values of sliders are only read: they belong to this computer.
$ErrorActionPreference='Stop'
[Console]::InputEncoding=[Console]::OutputEncoding=New-Object System.Text.UTF8Encoding $false
Add-Type -AssemblyName UIAutomationClient,UIAutomationTypes
$A=[System.Windows.Automation.AutomationElement];$S=[System.Windows.Automation.TreeScope]
$all=[System.Windows.Automation.Condition]::TrueCondition
function Parts($h){$A::FromHandle([IntPtr][long]$h).FindAll($S::Children,$all)}
function Pattern($e,$kind){$p=$null;if($e.TryGetCurrentPattern(($kind)::Pattern,[ref]$p)){$p}}
function Find-Part($h,$name){
    foreach($e in Parts $h){if($e.Current.Name -eq $name -or $e.Current.Name.StartsWith("$name,")){return $e}}
    throw "no $name"
}
'ready'
while($line=[Console]::In.ReadLine()){
    $w=$line.Split("`t")
    try{
        $t=[Diagnostics.Stopwatch]::StartNew()
        $out=switch($w[0]){
            list{
                $root=$A::FromHandle([IntPtr][long]$w[1])
                $rows=foreach($e in Parts $w[1]){
                    $c=$e.Current;$r=$c.BoundingRectangle
                    $toggle=Pattern $e ([System.Windows.Automation.TogglePattern])
                    $range=Pattern $e ([System.Windows.Automation.RangeValuePattern])
                    $value=Pattern $e ([System.Windows.Automation.ValuePattern])
                    $choice=Pattern $e ([System.Windows.Automation.SelectionItemPattern])
                    @{name=$c.Name;hint=$c.HelpText;kind=$c.ControlType.ProgrammaticName.Split('.')[1];focus=$c.HasKeyboardFocus;
                      box=@($r.Left,$r.Top,$r.Width,$r.Height);
                      on=$(if($toggle){$toggle.Current.ToggleState -eq 'On'}elseif($choice){$choice.Current.IsSelected});
                      value=$(if($range){$range.Current.Value}elseif($value){$value.Current.Value})}
                }
                @{title=$root.Current.Name;parts=@($rows)}
            }
            press{
                $e=Find-Part $w[1] $w[2]
                if($p=Pattern $e ([System.Windows.Automation.InvokePattern])){$p.Invoke()}
                elseif($p=Pattern $e ([System.Windows.Automation.TogglePattern])){$p.Toggle()}
                elseif($p=Pattern $e ([System.Windows.Automation.SelectionItemPattern])){$p.Select()}
                else{throw 'nothing to press'}
                @{}
            }
            write{(Pattern (Find-Part $w[1] $w[2]) ([System.Windows.Automation.ValuePattern])).SetValue($w[3]);@{}}
            focus{(Find-Part $w[1] $w[2]).SetFocus();@{}}
        }
        $out.ms=$t.Elapsed.TotalMilliseconds
        $out|ConvertTo-Json -Depth 5 -Compress
    }catch{@{error="$_"}|ConvertTo-Json -Compress}
}

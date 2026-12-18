[CmdletBinding()]
param([switch]$Unregister, [switch]$Build)
$ErrorActionPreference='Stop'
if($Build -and !$Unregister){
    $manifest=Join-Path $PSScriptRoot 'nativa\Cargo.toml'
    cargo build --manifest-path $manifest --release --locked
    if($LASTEXITCODE -ne 0){throw 'No se pudo compilar Notas.'}
    Copy-Item -LiteralPath (Join-Path $PSScriptRoot 'nativa\target\release\Notas.exe') -Destination (Join-Path $PSScriptRoot 'Notas.exe') -Force
}
$root=[Microsoft.Win32.Registry]::CurrentUser
$dest=Join-Path $env:LOCALAPPDATA 'Programs\NotasRust'
$exe=Join-Path $dest 'Notas.exe'
$prog='NotasRust.Document'
$cap='Software\NotasRust\Capabilities'
$app='Software\Classes\Applications\Notas.exe'
$verb='Software\Classes\*\shell\NotasRust'
$apppath='Software\Microsoft\Windows\CurrentVersion\App Paths\Notas.exe'
$types='txt','text','md','markdown','log','csv','tsv','ini','json','jsonl','xml','yaml','yml','toml','cfg','conf','srt','vtt','tex','sql','css','htm','html','js','ts','jsx','tsx','py','rs','c','cpp','h','hpp','java','cs','rb','go','php','ps1','bat','cmd','sh','lua','properties','nfo','svg','env'
$shell=New-Object -ComObject WScript.Shell
$links=@('Programs','SendTo','Desktop') | ForEach-Object {Join-Path $shell.SpecialFolders.Item($_) 'Notas.lnk'}
function Set-NotasValue($path,$name,$value,$kind='String'){
    $key=$root.CreateSubKey($path)
    try {$key.SetValue($name,$value,[Microsoft.Win32.RegistryValueKind]$kind)}finally{$key.Dispose()}
}
function Remove-NotasValue($path,$name){
    $key=$root.OpenSubKey($path,$true)
    if($key){try{$key.DeleteValue($name,$false)}finally{$key.Dispose()}}
}
$cmd='"'+$exe+'" "%1"'
$icon='"'+$exe+'",0'
if($Unregister){
    if($root.OpenSubKey($apppath).GetValue('') -ne $exe){throw 'No se reconoce la instalacion.'}
    foreach($type in $types){Remove-NotasValue "Software\Classes\.$type\OpenWithProgids" $prog}
    Remove-NotasValue 'Software\RegisteredApplications' 'NotasRust'
    foreach($path in $apppath,$app,$cap,$verb,"Software\Classes\$prog"){
        $root.DeleteSubKeyTree($path,$false)
    }
    foreach($link in $links){
        if((Test-Path -LiteralPath $link) -and $shell.CreateShortcut($link).TargetPath -eq $exe){Remove-Item -LiteralPath $link}
    }
} else {
    foreach($link in $links){
        if((Test-Path -LiteralPath $link) -and $shell.CreateShortcut($link).TargetPath -ne $exe){throw "Ya existe otro acceso directo en $link"}
    }
    if(!(Test-Path -LiteralPath $dest)){New-Item -ItemType Directory -Path $dest | Out-Null}
    foreach($file in 'Notas.exe','Notas.txt'){
        $src=Join-Path $PSScriptRoot $file
        $to=Join-Path $dest $file
        if(!(Test-Path -LiteralPath $to) -or (Get-FileHash -LiteralPath $src).Hash -ne (Get-FileHash -LiteralPath $to).Hash){
            Copy-Item -LiteralPath $src -Destination $to -Force
        }
    }
    Set-NotasValue $apppath '' $exe
    Set-NotasValue $app 'FriendlyAppName' 'Notas'
    Set-NotasValue "$app\DefaultIcon" '' $icon
    Set-NotasValue "$app\shell\open\command" '' $cmd
    Set-NotasValue "Software\Classes\$prog" '' 'Documento de texto de Notas'
    Set-NotasValue "Software\Classes\$prog\DefaultIcon" '' $icon
    Set-NotasValue "Software\Classes\$prog\shell\open" 'MultiSelectModel' 'Document'
    Set-NotasValue "Software\Classes\$prog\shell\open\command" '' $cmd
    Set-NotasValue $cap 'ApplicationName' 'Notas'
    Set-NotasValue $cap 'ApplicationDescription' 'Editor de texto y biblioteca de notas locales'
    Set-NotasValue $cap 'ApplicationIcon' $icon
    Set-NotasValue 'Software\RegisteredApplications' 'NotasRust' $cap
    Set-NotasValue $verb '' 'Abrir con Notas'
    Set-NotasValue $verb 'Icon' $icon
    Set-NotasValue $verb 'MultiSelectModel' 'Document'
    Set-NotasValue "$verb\command" '' $cmd
    foreach($type in $types){
        Set-NotasValue "$app\SupportedTypes" ".$type" ''
        Set-NotasValue "$cap\FileAssociations" ".$type" $prog
        Set-NotasValue "Software\Classes\.$type\OpenWithProgids" $prog ([byte[]]@()) 'None'
    }
    foreach($link in $links){
        $shortcut=$shell.CreateShortcut($link)
        $shortcut.TargetPath=$exe
        $shortcut.WorkingDirectory=$dest
        $shortcut.IconLocation="$exe,0"
        $shortcut.Description='Abrir Notas y editar archivos de texto'
        $shortcut.Save()
    }
}
if(!('NotasShellRefresh' -as [type])){
    Add-Type -TypeDefinition 'using System.Runtime.InteropServices;public class NotasShellRefresh{[DllImport("shell32.dll")] public static extern void SHChangeNotify(int e, uint flags,System.IntPtr a,System.IntPtr b);}'
}
[NotasShellRefresh]::SHChangeNotify(0x08000000,0,[IntPtr]::Zero,[IntPtr]::Zero)



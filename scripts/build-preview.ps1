# Build a local Windows preview with the application icon. No release or upload.
param([switch]$SkipBuild, [switch]$Peak)
$ErrorActionPreference='Stop'
$project=Split-Path $PSScriptRoot -Parent
Push-Location $project
try {
    $target = if ($Peak) { 'target' } else { 'target/global' }
    if(-not $SkipBuild){
        . .\scripts\env.ps1
        cargo build --locked --release --target-dir $target --bin keyboom-desktop
        if ($LASTEXITCODE){throw 'Build failed'}
    }
    $bin=Join-Path $target 'release/keyboom-desktop.exe'
    # Keep diagnostic builds out of previews, including when reusing a binary.
    # Optimized flag comparisons may not keep literal command-line strings.
    # Check a CSV header and output path even on machines without Node.js.
    $binaryText = [Text.Encoding]::ASCII.GetString([IO.File]::ReadAllBytes((Resolve-Path -LiteralPath $bin).Path))
    if ($binaryText.Contains('idle_s,idle_cpu_ms') -or $binaryText.Contains('measurements/') -or $binaryText.Contains('--lab-child')) {
        throw 'Use the normal desktop build for local previews'
    }
    if (Get-Command node -ErrorAction SilentlyContinue) {
        node scripts/check-offline.mjs $bin
        if ($LASTEXITCODE) { throw 'The desktop privacy check failed' }
    }
    $out=if ($Peak) { 'dist/KeyBoom-M2.4' } else { 'dist/KeyBoom-M2.1' }
    New-Item -ItemType Directory -Force $out,'target/package' | Out-Null
    $exe=Join-Path $project 'target/package/KeyBoom.exe'
    Copy-Item -LiteralPath $bin -Destination $exe -Force
    if(-not ('KeyBoomPackage' -as [type])){
        Add-Type -TypeDefinition @"
using System;
using System.Runtime.InteropServices;
using System.IO;
using System.ComponentModel;
public static class KeyBoomPackage {
    [DllImport("kernel32.dll", CharSet=CharSet.Unicode, SetLastError=true)]
    static extern IntPtr BeginUpdateResourceW(string filename, bool deleteAll);
    [DllImport("kernel32.dll", CharSet=CharSet.Unicode, SetLastError=true)]
    static extern bool UpdateResourceW(IntPtr h, IntPtr type, IntPtr name, ushort language, byte[] data, uint size);
    [DllImport("kernel32.dll", CharSet=CharSet.Unicode, SetLastError=true)]
    static extern bool EndUpdateResourceW(IntPtr h,bool discard);
    static void Write(IntPtr h,int type,int id,byte[] data){
        if(!UpdateResourceW(h,(IntPtr)type,(IntPtr)id,0,data,(uint)data.Length))throw new Win32Exception();
    }
    public static void AddIcons(string exe, byte[] ico){
        IntPtr h=BeginUpdateResourceW(exe,false);
        if(h==IntPtr.Zero)throw new Win32Exception();
        bool discard=true;
        try {
            using(var group=new MemoryStream())
            using(var output=new BinaryWriter(group)){
                output.Write(ico,0,6);
                int n=BitConverter.ToUInt16(ico,4);
                for (int i=0; i<n; ++i) {
                    int pos=6+16*i;
                    output.Write(ico,pos,12);
                    output.Write((ushort)(i+1));
                    int size=BitConverter.ToInt32(ico,pos+8);
                    int offset=BitConverter.ToInt32(ico,pos+12);
                    byte[] png=new byte[size];
                    Array.Copy(ico,offset,png,0,size);
                    Write(h,3,i+1,png);
                }
                Write(h,14,1,group.ToArray());
            }
            discard=false;
        } finally {if(!EndUpdateResourceW(h,discard)) throw new Win32Exception();}
    }
}
"@
    }
    [KeyBoomPackage]::AddIcons($exe,[IO.File]::ReadAllBytes((Resolve-Path 'assets/keyboom.ico').Path))
    Copy-Item -LiteralPath $exe -Destination "$out/KeyBoom.exe" -Force
    # Keep a user's local exclusions when updating the preview.
    foreach($name in 'KeyBoom-Exclude.txt','使用说明.txt','输入框测试.cmd'){
        $src=Join-Path 'scripts/package' $name
        if($name -ne 'KeyBoom-Exclude.txt' -or -not(Test-Path -LiteralPath "$out/$name")){
            Copy-Item -LiteralPath $src -Destination "$out/$name"
        }
    }
    Get-Item "$out/KeyBoom.exe" | Select-Object FullName,Length
} finally {Pop-Location}

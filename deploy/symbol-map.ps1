#requires -Version 7
<#
.SYNOPSIS
  Writes a text that says which function and line every place of okey.exe comes from, for
  deploy\find-place.ps1.

.DESCRIPTION
  Called by deploy\package.ps1. Reads the .pdb next to the program with dbghelp.dll, which is part
  of Windows. The .pdb itself is not kept: the linker writes folders of this computer into it.

  The text has three parts with an empty line between them: what it belongs to; one line per
  function and line of code; and for every place where something new begins, the numbers of those
  lines, the innermost first (functions the compiler put into others).

.PARAMETER Part
  Used by the script itself: dbghelp works on one thing at a time, so several processes share the
  work.
#>
param(
    [Parameter(Mandatory)] [string] $Program,
    [Parameter(Mandatory)] [string] $Version,
    [Parameter(Mandatory)] [string] $Out,
    [int] $Part = -1,
    [int] $Parts = [Math]::Clamp([Environment]::ProcessorCount / 2, 1, 8)
)
$ErrorActionPreference = 'Stop'
$Program = (Resolve-Path $Program).Path

# --- Where the code is in the program: only the section .text is run.
$bytes = [IO.File]::ReadAllBytes($Program)
$header = [BitConverter]::ToInt32($bytes, 0x3C)
$sections = $header + 24 + [BitConverter]::ToUInt16($bytes, $header + 20)
$code = foreach ($i in 0..([BitConverter]::ToUInt16($bytes, $header + 6) - 1)) {
    $at = $sections + 40 * $i
    if ([Text.Encoding]::ASCII.GetString($bytes, $at, 8).TrimEnd("`0") -eq '.text') {
        @{ Start = [BitConverter]::ToUInt32($bytes, $at + 12); Size = [BitConverter]::ToUInt32($bytes, $at + 8) }
    }
}
if (-not $code) { throw "$Program has no section .text" }
$end = $code.Start + $code.Size

if ($Part -ge 0) {
    Add-Type -TypeDefinition @'
using System;
using System.Collections.Generic;
using System.IO;
using System.Runtime.InteropServices;
using System.Text;

/// <summary>Functions and lines of a program, read from its .pdb by dbghelp.dll.</summary>
public static class OkeySymbols
{
    const string Library = "dbghelp.dll";
    const int NameLength = 1024;
    /// <summary>Any address will do: the program is only looked at, not run.</summary>
    const ulong Base = 0x140000000;
    static readonly IntPtr Session = new IntPtr(0x4F4B);

    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
    struct Symbol
    {
        public uint SizeOfStruct, TypeIndex;
        public ulong Reserved0, Reserved1;
        public uint Index, Size;
        public ulong ModBase;
        public uint Flags;
        public ulong Value, Address;
        public uint Register, Scope, Tag, NameLen, MaxNameLen;
        [MarshalAs(UnmanagedType.ByValTStr, SizeConst = NameLength)] public string Name;
    }

    [StructLayout(LayoutKind.Sequential)]
    struct Line
    {
        public uint SizeOfStruct;
        public IntPtr Key;
        public uint Number;
        public IntPtr File;
        public ulong Address;
    }

    [DllImport(Library)] static extern uint SymSetOptions(uint options);
    [DllImport(Library, SetLastError = true, CharSet = CharSet.Unicode)]
    static extern bool SymInitializeW(IntPtr session, string folders, bool invade);
    [DllImport(Library, SetLastError = true, CharSet = CharSet.Unicode)]
    static extern ulong SymLoadModuleExW(IntPtr session, IntPtr file, string program, string name, ulong start, uint size, IntPtr data, uint flags);
    [DllImport(Library)] static extern uint SymAddrIncludeInlineTrace(IntPtr session, ulong address);
    [DllImport(Library)]
    static extern bool SymQueryInlineTrace(IntPtr session, ulong start, uint startContext, ulong startReturn, ulong address, out uint context, out uint frame);
    [DllImport(Library, CharSet = CharSet.Unicode)]
    static extern bool SymFromInlineContextW(IntPtr session, ulong address, uint context, out ulong offset, ref Symbol symbol);
    [DllImport(Library, CharSet = CharSet.Unicode)]
    static extern bool SymFromAddrW(IntPtr session, ulong address, out ulong offset, ref Symbol symbol);
    [DllImport(Library, CharSet = CharSet.Unicode)]
    static extern bool SymGetLineFromInlineContextW(IntPtr session, ulong address, uint context, ulong start, out uint offset, ref Line line);

    /// <summary>Opens the program and the .pdb that was made with it. Nothing is looked for in other folders or on the network.</summary>
    public static void Open(string program)
    {
        // Undecorated names, lines, no message boxes, only the .pdb that belongs to the program, no prompts.
        SymSetOptions(0x2 | 0x10 | 0x200 | 0x400 | 0x80000);
        if (!SymInitializeW(Session, Path.GetDirectoryName(program), false)
            || SymLoadModuleExW(Session, IntPtr.Zero, program, null, Base, 0, IntPtr.Zero, 0) == 0)
            throw new InvalidOperationException("dbghelp: error " + Marshal.GetLastWin32Error());
    }

    static string Describe(ulong address, uint context, bool isWholeFunction)
    {
        var symbol = new Symbol { SizeOfStruct = 88, MaxNameLen = NameLength - 1 };
        ulong offset;
        bool hasName = isWholeFunction
            ? SymFromAddrW(Session, address, out offset, ref symbol)
            : SymFromInlineContextW(Session, address, context, out offset, ref symbol);
        var line = new Line { SizeOfStruct = (uint)Marshal.SizeOf<Line>() };
        uint lineOffset;
        bool hasLine = SymGetLineFromInlineContextW(Session, address, context, 0, out lineOffset, ref line);
        return (hasName ? symbol.Name : "?") + "\t" + (hasLine ? Marshal.PtrToStringUni(line.File) + ":" + line.Number : "?");
    }

    /// <summary>Functions an address is in, the innermost first, the one that exists by itself last.</summary>
    static IEnumerable<string> At(ulong address)
    {
        uint inlined = SymAddrIncludeInlineTrace(Session, address), context = 0, frame;
        if (inlined > 0 && !SymQueryInlineTrace(Session, address, 0, address, address, out context, out frame)) inlined = 0;
        for (uint i = 0; i < inlined; i++) yield return Describe(address, context + i, false);
        yield return Describe(address, inlined > 0 ? context + inlined : 0, true);
    }

    /// <summary>Writes the lines and places from start up to end.</summary>
    public static void Write(string path, uint start, uint end)
    {
        var numbers = new Dictionary<string, int>();
        var lines = new StringBuilder();
        var places = new StringBuilder();
        string last = null;
        for (uint offset = start; offset < end; offset++)
        {
            var chain = new List<int>();
            foreach (string text in At(Base + offset))
            {
                int number;
                if (!numbers.TryGetValue(text, out number))
                {
                    number = numbers.Count;
                    numbers.Add(text, number);
                    lines.Append(text).Append('\n');
                }
                chain.Add(number);
            }
            string now = string.Join(" ", chain);
            if (now == last) continue;
            places.Append(offset.ToString("X")).Append('\t').Append(now).Append('\n');
            last = now;
        }
        File.WriteAllText(path, lines + "\n" + places);
    }
}
'@
    [OkeySymbols]::Open($Program)
    $step = [uint32][Math]::Ceiling($code.Size / $Parts)
    $start = $code.Start + $step * $Part
    [OkeySymbols]::Write($Out, $start, [Math]::Min($start + $step, $end))
    exit 0
}

# --- Several processes, each with its own share of the program.
$script = $PSCommandPath
$failed = 0..($Parts - 1) | ForEach-Object -ThrottleLimit $Parts -Parallel {
    $said = pwsh -NoProfile -File $using:script -Program $using:Program -Version $using:Version -Out "$using:Out.$_" -Part $_ -Parts $using:Parts 2>&1
    if ($LASTEXITCODE) { "part ${_}: $said" }
}
if ($failed) { throw "symbols of ${Program}:`n$($failed -join "`n")" }

# --- One text: every part has numbered its lines from 0.
$numbers = [Collections.Generic.Dictionary[string, int]]::new()
$places = [Collections.Generic.List[string]]::new()
$withoutLine = 0
foreach ($i in 0..($Parts - 1)) {
    $lines, $own = [IO.File]::ReadAllText("$Out.$i") -split "`n`n", 2
    $number = foreach ($line in $lines -split "`n") {
        if (-not $numbers.ContainsKey($line)) { $numbers.Add($line, $numbers.Count) }
        $numbers[$line]
    }
    $texts = $lines -split "`n"
    foreach ($place in $own.TrimEnd("`n") -split "`n") {
        $offset, $chain = $place -split "`t"
        $chain = [int[]]($chain -split ' ')
        if ($texts[$chain[-1]].EndsWith("`t?")) { $withoutLine++ }
        $places.Add("$offset`t$($number[$chain] -join ' ')")
    }
    Remove-Item "$Out.$i"
}
# Without the right .pdb there are hardly any names and no lines at all.
if (-not ($numbers.Keys | Where-Object { $_ -match '::crash_note::windows_stops_okey\t.*crash_note\.rs:\d+$' })) { throw "the symbols of $Program do not know where failures are noted: is the .pdb next to it?" }
if ($withoutLine -gt $places.Count / 20) { throw "$withoutLine of $($places.Count) places of $Program have no line" }

$about = 'OKey symbol map 1', "version $Version", "sha256 $((Get-FileHash $Program -Algorithm SHA256).Hash.ToLower())", "size $($bytes.Length)", "code $($code.Start.ToString('X')) $($end.ToString('X'))"
[IO.File]::WriteAllText($Out, "$($about -join "`n")`n`n$($numbers.Keys -join "`n")`n`n$($places -join "`n")`n", [Text.UTF8Encoding]::new($false))
Write-Host "$($places.Count) places, $withoutLine of them without a line"
exit 0

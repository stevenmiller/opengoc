# SPDX-License-Identifier: GPL-3.0-or-later
# Check an executable's actual RT_GROUP_ICON resource, without running the executable.
if (-not ('OpenGocIconResource' -as [type])) {
    Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class OpenGocIconResource {
    [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
    public static extern IntPtr LoadLibraryEx(string path, IntPtr file, uint flags);
    [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
    public static extern IntPtr FindResource(IntPtr module, IntPtr name, IntPtr type);
    [DllImport("kernel32.dll")]
    public static extern bool FreeLibrary(IntPtr module);
}
'@
}
function Assert-ExeIcon([string]$Path) {
    $module = [OpenGocIconResource]::LoadLibraryEx($Path, [IntPtr]::Zero, 2)
    if ($module -eq [IntPtr]::Zero) { throw "Cannot read executable resources: $Path" }
    try {
        if ([OpenGocIconResource]::FindResource($module, [IntPtr]1, [IntPtr]14) -eq [IntPtr]::Zero) {
            throw "Executable is missing its application icon: $Path"
        }
    } finally { [void][OpenGocIconResource]::FreeLibrary($module) }
}

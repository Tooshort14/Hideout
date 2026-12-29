# What try.mjs needs from Windows. Only for GitHub's PC, where the "game" is a window made here.
#   pc.ps1 game <file>          a window with the game's title, over the whole screen, until it's stopped. Shows that
#                               picture once there is one. While <file>.window is there, it's a window with a title bar
#                               that reaches down behind the taskbar
#   pc.ps1 size                 how big the screen is
#   pc.ps1 free                 where the taskbar starts
#   pc.ps1 picture <file>       the whole screen
#   pc.ps1 minimize | restore   Hideout's own window
#   pc.ps1 over                 the windows over the game that show, as left,top,width,height
param([string]$do, [string]$file)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type @'
using System; using System.Text; using System.Collections.Generic; using System.Runtime.InteropServices;
public static class W {
  public delegate bool Each(IntPtr h, IntPtr l);
  [StructLayout(LayoutKind.Sequential)] public struct R { public int L, T, Rr, B; }
  [DllImport("user32.dll")] public static extern bool EnumWindows(Each f, IntPtr l);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int GetWindowText(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out R r);
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int how);
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  public static List<IntPtr> Named(string name) {
    var all = new List<IntPtr>();
    EnumWindows((h, l) => { var s = new StringBuilder(256); GetWindowText(h, s, 256); if (s.ToString() == name && IsWindowVisible(h)) all.Add(h); return true; }, IntPtr.Zero);
    return all;
  }
}
'@
[void][W]::SetProcessDPIAware()
switch ($do) {
  'game' {
    $f = New-Object System.Windows.Forms.Form
    $f.Text = 'Torchlight: Infinite'; $f.FormBorderStyle = 'None'; $f.WindowState = 'Maximized'
    $f.BackColor = [System.Drawing.Color]::FromArgb(107, 83, 65)
    $l = New-Object System.Windows.Forms.Label
    $l.Text = 'a pretend game'; $l.AutoSize = $true; $l.ForeColor = 'White'; $l.Font = New-Object System.Drawing.Font('Segoe UI', 28); $l.Location = '60,60'
    $f.Controls.Add($l)
    $t = New-Object System.Windows.Forms.Timer
    $t.Interval = 300
    $t.Add_Tick({ if (-not $f.BackgroundImage -and (Test-Path $file)) { try { $f.BackgroundImage = [System.Drawing.Image]::FromFile($file); $f.BackgroundImageLayout = 'None'; $l.Visible = $false } catch { } } })
    $t.Add_Tick({
      $low = Test-Path "$file.window"
      if ($low -and $f.FormBorderStyle -eq 'None') {
        $s = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
        $f.WindowState = 'Normal'; $f.FormBorderStyle = 'Sizable'; $f.SetBounds(200, $s.Height - 690, 1200, 700)
      } elseif (-not $low -and $f.FormBorderStyle -ne 'None') { $f.FormBorderStyle = 'None'; $f.WindowState = 'Maximized' }
    })
    $t.Start()
    [System.Windows.Forms.Application]::Run($f)
  }
  'size' { $s = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds; "$($s.Width) $($s.Height)" }
  'free' { [System.Windows.Forms.Screen]::PrimaryScreen.WorkingArea.Bottom }
  'picture' {
    $s = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
    $b = New-Object System.Drawing.Bitmap $s.Width, $s.Height
    [System.Drawing.Graphics]::FromImage($b).CopyFromScreen($s.Location, [System.Drawing.Point]::Empty, $s.Size)
    $b.Save($file, [System.Drawing.Imaging.ImageFormat]::Png)
  }
  'minimize' { foreach ($h in [W]::Named('Hideout')) { [void][W]::ShowWindow($h, 6) } }
  'restore' { foreach ($h in [W]::Named('Hideout')) { [void][W]::ShowWindow($h, 9); [void][W]::SetForegroundWindow($h) } }
  'over' { foreach ($h in [W]::Named('Hideout over the game')) { $r = New-Object W+R; [void][W]::GetWindowRect($h, [ref]$r); "$($r.L),$($r.T),$($r.Rr - $r.L),$($r.B - $r.T)" } }
  default { throw "pc.ps1 doesn't know '$do'" }
}

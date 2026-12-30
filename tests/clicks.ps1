# Start tests/windows.ps1 first. Uses the real mouse for about ten seconds.
param($S = $env:TEMP)
Add-Type -AssemblyName System.Drawing
Add-Type @'
using System;using System.Text;using System.Threading;using System.Runtime.InteropServices;
public class T{ public delegate bool P(IntPtr h,IntPtr l);[DllImport("user32")]static extern bool EnumWindows(P p,IntPtr l);[DllImport("user32")]public static extern bool IsWindowVisible(IntPtr h);[DllImport("user32",CharSet=CharSet.Unicode)]static extern int GetClassName(IntPtr h,StringBuilder s,int n);[DllImport("user32")]public static extern bool GetWindowRect(IntPtr h,out R r);[DllImport("user32")]static extern IntPtr GetWindowLongPtr(IntPtr h,int i);[DllImport("user32",CharSet=CharSet.Unicode)]public static extern IntPtr FindWindow(string c,string t);[DllImport("user32")]public static extern bool ShowWindow(IntPtr h,int n);[DllImport("user32")]public static extern bool SetWindowPos(IntPtr h,IntPtr a,int x,int y,int w,int t,uint f);[DllImport("user32")]static extern bool SetCursorPos(int x,int y);[DllImport("user32")]static extern bool GetCursorPos(out Pt p);[DllImport("user32")]static extern void mouse_event(uint f,int x,int y,uint d,IntPtr e);[DllImport("user32")]static extern IntPtr WindowFromPoint(Pt p);[DllImport("user32")]public static extern bool IsZoomed(IntPtr h);[DllImport("user32")]public static extern bool IsWindowArranged(IntPtr h);[DllImport("user32")]public static extern IntPtr GetForegroundWindow();[DllImport("user32")]public static extern bool SetForegroundWindow(IntPtr h);[DllImport("user32")]public static extern bool PostMessage(IntPtr h,uint m,IntPtr w,IntPtr l);[DllImport("user32")]static extern void keybd_event(byte k,byte s,uint f,IntPtr e);[DllImport("user32")]public static extern bool SetProcessDpiAwarenessContext(IntPtr v);
public struct R{public int l,t,r,b;} public struct Pt{public int x,y;}
public static IntPtr Btn(IntPtr t){IntPtr o=IntPtr.Zero;EnumWindows((h,l)=>{var s=new StringBuilder(99);GetClassName(h,s,99);if(s.ToString()=="ScreenHopButton"&&GetWindowLongPtr(h,-21)==t)o=h;return true;},IntPtr.Zero);return o;}
public static string Rc(IntPtr h){R r;GetWindowRect(h,out r);return r.l+","+r.t+","+(r.r-r.l)+"x"+(r.b-r.t);}
public static string St(IntPtr h){var b=Btn(h);return Rc(h)+(IsZoomed(h)?" MAX":"")+(IsWindowArranged(h)?" SNAP":"")+(GetForegroundWindow()==h?" front":"")+" | btn "+(b==IntPtr.Zero?"none":(IsWindowVisible(b)?Rc(b):"hidden"));}
public static string Click(IntPtr t){var b=Btn(t);if(b==IntPtr.Zero||!IsWindowVisible(b))return "NO BUTTON";R r;GetWindowRect(b,out r);Pt c;GetCursorPos(out c);Pt p;p.x=(r.l+r.r)/2;p.y=(r.t+r.b)/2;SetCursorPos(p.x,p.y);Thread.Sleep(60);string res="clicked";Pt n;GetCursorPos(out n);IntPtr wf=WindowFromPoint(p);if(n.x!=p.x||n.y!=p.y)return "MOUSE MOVED BY SOMEONE";if(wf!=b){var cs=new StringBuilder(99);GetClassName(wf,cs,99);res="COVERED by "+cs+" "+Rc(wf)+" hwnd "+wf+" btn "+b;}else{mouse_event(2,0,0,0,IntPtr.Zero);Thread.Sleep(40);GetCursorPos(out n);mouse_event(4,0,0,0,IntPtr.Zero);if(n.x!=p.x||n.y!=p.y)res="clicked but mouse was moved by someone";}Thread.Sleep(60);SetCursorPos(c.x,c.y);Thread.Sleep(450);return res;}
public static void Drag(IntPtr t,int dx,int dy){R r;GetWindowRect(t,out r);Pt c;GetCursorPos(out c);int x=r.l+200,y=r.t+16;SetCursorPos(x,y);Thread.Sleep(50);mouse_event(2,0,0,0,IntPtr.Zero);for(int i=1;i<=20;i++){SetCursorPos(x+dx*i/20,y+dy*i/20);Thread.Sleep(15);}}
public static void Drop(){mouse_event(4,0,0,0,IntPtr.Zero);Thread.Sleep(400);}
public static void WinKey(byte k){keybd_event(0x5B,0,0,IntPtr.Zero);keybd_event(k,0,1,IntPtr.Zero);keybd_event(k,0,3,IntPtr.Zero);keybd_event(0x5B,0,2,IntPtr.Zero);Thread.Sleep(900);}
public static void Esc(){keybd_event(27,0,0,IntPtr.Zero);keybd_event(27,0,2,IntPtr.Zero);Thread.Sleep(400);}
}
'@
[void][T]::SetProcessDpiAwarenessContext([IntPtr](-4))
function Shot($h,$name){ $r=New-Object T+R; [void][T]::GetWindowRect($h,[ref]$r); $t=New-Object Drawing.Bitmap 420,40; $q=[Drawing.Graphics]::FromImage($t); $q.CopyFromScreen($r.r-420,[Math]::Max(0,$r.t),0,0,$t.Size); $i=New-Object Drawing.Bitmap 1260,120; $g=[Drawing.Graphics]::FromImage($i); $g.InterpolationMode='NearestNeighbor'; $g.DrawImage($t,0,0,1260,120); $i.Save("$S\$name.png") }
$a=[T]::FindWindow([NullString]::Value,'HopTest A'); $b=[T]::FindWindow([NullString]::Value,'HopTest B'); $p=[T]::FindWindow([NullString]::Value,'HopTest Panel')
if($a -eq [IntPtr]::Zero -or $b -eq [IntPtr]::Zero -or [T]::GetForegroundWindow() -eq [IntPtr]::Zero){ "ABORT: test windows missing or screen locked"; exit 1 }
"start A: $([T]::St($a))"; "start B: $([T]::St($b))"; "panel:   $([T]::St($p))"
Shot $b 'native'
"-- normal: B $([T]::Click($b)) -> $([T]::St($b))"
"-- back:   B $([T]::Click($b)) -> $([T]::St($b))"
"-- A partly covered by B, panel follows: $([T]::Click($a))"
"   A $([T]::St($a))"; "   panel $([T]::St($p))"
"-- back: $([T]::Click($a)) A $([T]::St($a))"; "   panel $([T]::St($p))"
[void][T]::ShowWindow($b,3); Start-Sleep -Milliseconds 700
"max B: $([T]::St($b))"; Shot $b 'max'
"-- max: $([T]::Click($b)) -> $([T]::St($b))"
[void][T]::ShowWindow($b,9); Start-Sleep -Milliseconds 600
"   restored: $([T]::St($b))   (was 500,120 900x400, want 2420,120)"
"-- back: $([T]::Click($b)) -> $([T]::St($b))"
[void][T]::SetForegroundWindow($b); [T]::WinKey(0x25); [T]::Esc()
"snap B: $([T]::St($b))"
"-- snap: $([T]::Click($b)) -> $([T]::St($b))"
"-- back: $([T]::Click($b)) -> $([T]::St($b))"
[void][T]::ShowWindow($b,9); [void][T]::SetWindowPos($b,[IntPtr]::Zero,500,120,900,400,4); Start-Sleep -Milliseconds 500
[T]::Drag($b,150,120); "drag (still held): $([T]::St($b))"; Shot $b 'drag'; [T]::Drop(); "dropped: $([T]::St($b))"
[void][T]::ShowWindow($b,6); Start-Sleep -Milliseconds 500; "minimized: $([T]::St($b))"
[void][T]::ShowWindow($b,9); Start-Sleep -Milliseconds 700; "restored: $([T]::St($b))"
$t=[T]::FindWindow([NullString]::Value,"HopTest Top"); "top before: $([T]::St($t))"; "-- topmost: $([T]::Click($t)) -> $([T]::St($t))"
$u=[T]::FindWindow([NullString]::Value,"HopTest Full"); "full screen: $([T]::St($u))"
[void][T]::PostMessage($b,16,[IntPtr]::Zero,[IntPtr]::Zero); Start-Sleep -Milliseconds 700; "closed: button $([T]::Btn($b))"

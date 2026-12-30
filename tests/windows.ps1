Add-Type -AssemblyName System.Windows.Forms
$f=New-Object Windows.Forms.Form; $f.Text='HopTest A'; $f.StartPosition='Manual'; $f.SetBounds(100,420,800,500)
$g=New-Object Windows.Forms.Form; $g.Text='HopTest B'; $g.StartPosition='Manual'; $g.SetBounds(500,120,900,400); $g.BackColor='DarkSeaGreen'
$p=New-Object Windows.Forms.Form; $p.Text='HopTest Panel'; $p.StartPosition='Manual'; $p.SetBounds(200,600,300,150)
$f.Add_Shown({ $g.Show(); $p.Show($f) })
$t=New-Object Windows.Forms.Form; $t.Text='HopTest Top'; $t.TopMost=$true; $t.StartPosition='Manual'; $t.SetBounds(1450,560,400,300)
$u=New-Object Windows.Forms.Form; $u.Text='HopTest Full'; $u.StartPosition='Manual'; $u.SetBounds(2000,300,500,300)
$k=New-Object Windows.Forms.Timer; $k.Interval=12000; $k.add_Tick({ $k.Stop(); $u.FormBorderStyle='None'; $u.WindowState='Maximized' }); $k.Start()
$f.Add_Shown({ $t.Show(); $u.Show() })
[Windows.Forms.Application]::Run($f)

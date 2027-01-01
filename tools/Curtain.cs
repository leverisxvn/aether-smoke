// Stands in for Explorer in the login test, and for a program that starts with Windows.
// Without arguments: has the taskbar's window class and notes which shell is set.
using System;using System.IO;using System.Runtime.InteropServices;using System.Windows.Forms;using Microsoft.Win32;
class Curtain:NativeWindow{
  [StructLayout(LayoutKind.Sequential,CharSet=CharSet.Unicode)]struct WC{public uint style;public IntPtr proc;public int a,b;public IntPtr inst,icon,cursor,bg;public string menu,name;}
  [DllImport("user32",CharSet=CharSet.Unicode)]static extern ushort RegisterClassW(ref WC c);
  [DllImport("user32",CharSet=CharSet.Unicode)]static extern IntPtr CreateWindowExW(int x,string c,string t,uint s,int l,int o,int w,int h,IntPtr p,IntPtr m,IntPtr i,IntPtr d);
  delegate IntPtr Proc(IntPtr h,uint m,IntPtr w,IntPtr l);
  [DllImport("user32",CharSet=CharSet.Unicode)]static extern IntPtr DefWindowProcW(IntPtr h,uint m,IntPtr w,IntPtr l);
  static IntPtr Handle2(IntPtr h,uint m,IntPtr w,IntPtr l){if(m==2)Application.ExitThread();return DefWindowProcW(h,m,w,l);}
  static Proc keep=Handle2;
  static void Main(string[] a){
    string log=Environment.GetEnvironmentVariable("AETHER_CURTAIN");
    if(a.Length>0&&a[0]=="icon"){
      // A program with an icon in the tray, as WinForms makes it.
      var i=new NotifyIcon{Icon=System.Drawing.SystemIcons.Shield,Text="Sample in the tray",Visible=true};
      Action<string> say=s=>File.AppendAllText(log,"tray "+s+"\n");
      i.MouseClick+=(o,e)=>say(e.Button.ToString());i.MouseDoubleClick+=(o,e)=>say("Double");
      i.BalloonTipClicked+=delegate{say("Answer");};
      var b=new Timer{Interval=600};b.Tick+=delegate{b.Stop();i.ShowBalloonTip(5000,"Sample title","Sample text",ToolTipIcon.Info);say("There");};b.Start();
      var e2=new Timer{Interval=30000};e2.Tick+=delegate{i.Dispose();Application.ExitThread();};e2.Start();
      Application.Run();return;}
    if(a.Length>0){File.AppendAllText(log,"item "+string.Join("|",a)+"\n");return;}
    string key=Environment.GetEnvironmentVariable("AETHER_SEAT_TEST").Split('|')[0];object v;
    using(var k=Registry.CurrentUser.OpenSubKey(key))v=k==null?null:k.GetValue("Shell");
    File.AppendAllText(log,"explorer "+(v??"-")+"\n");
    var c=new WC{proc=Marshal.GetFunctionPointerForDelegate(keep),name="Shell_TrayWnd"};RegisterClassW(ref c);
    CreateWindowExW(0,"Shell_TrayWnd","Aether test",0x90000000,0,0,100,30,IntPtr.Zero,IntPtr.Zero,IntPtr.Zero,IntPtr.Zero);
    var t=new Timer{Interval=60000};t.Tick+=delegate{Application.ExitThread();};t.Start();Application.Run();
  }
}

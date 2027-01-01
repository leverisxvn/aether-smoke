// Deployment is deliberately per-user. The shell never loads the CLR or the wizard.
using System;
using System.IO;
using System.IO.Compression;
using System.Collections.Generic;
using System.Text;
using System.Reflection;
using System.Security.Cryptography;
using System.Runtime.InteropServices;
using System.Web.Script.Serialization;
using Microsoft.Win32;
using System.Linq;

namespace Aether {
  public sealed class Change {
    public string Id {get;set;}
    public string Before {get;set;}
    public string After {get;set;}
  }
  public sealed class Record {
    public string Version {get;set;}
    public List<Change> Changes {get;set;}
  }
  class Engine {
    [DllImport("user32.dll",EntryPoint="SystemParametersInfoW", SetLastError=true)]
    static extern bool GetSPI(uint action, uint ui, out int value, uint flags);
    [DllImport("user32.dll",EntryPoint="SystemParametersInfoW", SetLastError=true)]
    static extern bool SetSPI(uint action, uint ui, IntPtr value, uint flags);
    [DllImport("user32.dll",CharSet=CharSet.Unicode)]
    static extern IntPtr FindWindow(string cls, string title);
    static readonly JavaScriptSerializer Json=new JavaScriptSerializer();
    public static readonly string Version=typeof(Engine).Assembly.GetName().Version.ToString(3);
    const string Themes=@"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";
    const string Verb=@"Software\Classes\Directory\shell\AetherSmoke.Files";
    const string Advanced=@"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced";
    static readonly string[][] Values={
       new[]{Themes,"AppsUseLightTheme"},new[]{Themes,"SystemUsesLightTheme"},
       new[]{Themes,"EnableTransparency"},new[]{Advanced,"HideFileExt"},
       new[]{Advanced,"LaunchTo"}
    };
    public static readonly string[] Labels={"Giao diện tối cho ứng dụng","Giao diện tối cho Windows",
      "Tắt hiệu ứng trong suốt của Windows","Hiện phần mở rộng tệp","Mở Explorer tại This PC",
      "Giảm chuyển động của Windows","Chỉ hiện khung khi kéo cửa sổ","Thêm Aether Files vào menu thư mục"};
    readonly string root, programs, startup, home;
    readonly bool test;
    readonly string regRoot;
    readonly int[] mockMotion={1,1};
    public readonly Dictionary<string,string> Files=new Dictionary<string,string>();
    public string Journal {get{return Path.Combine(root,"install-v1.json");}}
    public bool Installed {get{return File.Exists(Journal);}}
    public string Folder {get{return root;}}
    public Engine(string fixture=null) {
      test=fixture!=null;
      home=Path.Combine(fixture??Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),"AetherSmoke");
      root=Path.Combine(home,"Core");
      programs=fixture??Environment.GetFolderPath(Environment.SpecialFolder.Programs);
      startup=fixture??Environment.GetFolderPath(Environment.SpecialFolder.Startup);
      regRoot=test?@"Software\AetherSmokeFixture-"+Guid.NewGuid().ToString("N") + @"\":"";
      Files["shell"]=Path.Combine(root,"Aether Shell.exe");
      Files["bar"]=Path.Combine(root,"Aether Bar.exe");
      Files["app"]=Path.Combine(root,"Aether App.exe");
      Files["profile"]=Path.Combine(home,"desktop-v1.json");
      Files["menu"]=Path.Combine(programs,"Aether Smoke.lnk");
      // Up to 1.5 there was a second way to start it. Its shortcut is only taken away.
      Files["lite"]=Path.Combine(programs,"Aether Lite.lnk");
      Files["login"]=Path.Combine(startup,"Aether Smoke Desktop.lnk");
    }
    static void Check(string file){
      if(!Path.IsPathRooted(file))throw new IOException("Cần đường dẫn tuyệt đối.");
      if((File.Exists(file)||Directory.Exists(file)) && (File.GetAttributes(file)&FileAttributes.ReparsePoint)!=0)
        throw new IOException("Không thay đổi liên kết "+file);
    }
    public void Preflight(bool removing) {
      if(!Environment.Is64BitOperatingSystem)throw new Exception("Cần Windows x64.");
      if(!test && (int.Parse((string)Registry.GetValue(@"HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows NT\CurrentVersion","CurrentBuildNumber","0"))<19044))
        throw new Exception("Cần Windows 10 build 19044 trở lên.");
      if(removing && Seated)throw new IOException("Tài khoản này đang đăng nhập thẳng vào Aether. Chạy Aether Shell.exe --unseat trước.");
      if(!test && (FindWindow("AetherShellHost",null)!=IntPtr.Zero || FindWindow("AetherBar",null)!=IntPtr.Zero))
        throw new Exception("Thoát Aether đang chạy trước. Trong Desktop, dùng Ctrl+Alt+F10.");
      if(!test && FindWindow("AetherApp",null)!=IntPtr.Zero)
        throw new Exception("Đóng các cửa sổ ứng dụng của Aether trước.");
      Check(home);Check(root);Check(Journal);Check(Marker);
      if(!removing && Pending)throw new IOException("Cần kiểm tra bản nâng cấp trước.");
      if(!removing && Installed)throw new Exception("Đã có bản cài. Hoàn tác bản cũ trước khi thay thế.");
      if(!removing && new DriveInfo(Path.GetPathRoot(root)).AvailableFreeSpace<24*1024*1024)
        throw new Exception("Cần 24 MiB trống trên ổ đích.");
    }
    // Whether this account signs in without Explorer. Its shell must not be taken away.
    bool Seated{get{
      if(test)return false;
      using(var k=Registry.CurrentUser.OpenSubKey(@"Software\Microsoft\Windows NT\CurrentVersion\Winlogon")){
        var shell=k==null?null:k.GetValue("Shell") as string;
        return shell!=null && shell.IndexOf(root,StringComparison.OrdinalIgnoreCase)>=0;
      }
    }}
    [DllImport("user32.dll")]
    static extern bool PostMessage(IntPtr h,uint m,IntPtr w,IntPtr l);
    public bool Running{get{return !test && (FindWindow("AetherShellHost",null)!=IntPtr.Zero || FindWindow("AetherBar",null)!=IntPtr.Zero);}}
    // Asks a running desktop to leave, the same way as Ctrl+Alt+F10. Nothing is ended by force.
    public void Leave(){
      if(!Running)return;
      PostMessage(FindWindow("AetherShellHost",null),0x10,IntPtr.Zero,IntPtr.Zero);
      for(int i=0;i<100 && Running;i++)System.Threading.Thread.Sleep(80);
    }
    // A copy of this installer stays with Aether, so Windows can remove it from Settings.
    const string Listed=@"Software\Microsoft\Windows\CurrentVersion\Uninstall\AetherSmoke";
    public string Keeper{get{return Path.Combine(root,"Aether Setup.exe");}}
    public void Register(){
      string me=typeof(Engine).Assembly.Location;
      if(string.IsNullOrEmpty(me))return;
      Check(Keeper);
      if(!string.Equals(me,Keeper,StringComparison.OrdinalIgnoreCase))Atomic(Keeper,File.ReadAllBytes(me),File.Exists(Keeper));
      using(var k=Registry.CurrentUser.CreateSubKey(regRoot+Listed)){
        k.SetValue("DisplayName","Aether Smoke");k.SetValue("DisplayVersion",Version);
        k.SetValue("Publisher","Aether Smoke");k.SetValue("DisplayIcon",Files["bar"]);
        k.SetValue("InstallLocation",root);
        k.SetValue("UninstallString","\""+Keeper+"\" --uninstall");
        k.SetValue("NoModify",1);k.SetValue("NoRepair",1);
        k.SetValue("EstimatedSize",(int)(new DirectoryInfo(root).GetFiles().Sum(f=>f.Length)/1024));
      }
    }
    // A program that runs cannot be deleted, but it can be moved out of the way.
    public static void Away(string file){
      if(!File.Exists(file))return;
      if(string.Equals(file,typeof(Engine).Assembly.Location,StringComparison.OrdinalIgnoreCase))
        File.Move(file,Path.Combine(Path.GetTempPath(),"Aether-Setup-"+Guid.NewGuid().ToString("N")+".old"));
      else File.Delete(file);
    }
    void Unregister(){
      try{Away(Keeper);}catch(IOException){}catch(UnauthorizedAccessException){}
      Registry.CurrentUser.DeleteSubKeyTree(regRoot+Listed,false);
    }
    static string Hash(byte[] data){
      using(var sha=SHA256.Create())return BitConverter.ToString(sha.ComputeHash(data)).Replace("-","");
    }
    public static byte[] Resource(string id){
      using(var stream=typeof(Engine).Assembly.GetManifestResourceStream(id))
      using(var ms=new MemoryStream()){
        if(stream==null)throw new IOException("Thiếu tài nguyên "+id);
        if(id=="bar"||id=="shell"||id=="app")using(var z=new DeflateStream(stream,CompressionMode.Decompress))z.CopyTo(ms);
        else stream.CopyTo(ms);
        return ms.ToArray();
      }
    }
    static int Option(string id){
      if(id.Length!=2 || id[0]!='w' || id[1]<'0' || id[1]>'6')throw new InvalidDataException("Mục lạ trong bản ghi.");
      return id[1]-'0';
    }
    string VerbPath(string id){return regRoot+Verb+(id=="command"?@"\command":"");}
    string Current(string id) {
      if(id=="verb"||id=="command"){
        using(var k=Registry.CurrentUser.OpenSubKey(VerbPath(id))){
          return k==null?null:k.GetValue("",null,RegistryValueOptions.DoNotExpandEnvironmentNames) as string;
        }
      }
      if(Files.ContainsKey(id)){
        string path=Files[id];Check(path);
        if(!File.Exists(path))return null;
        if(new FileInfo(path).Length>(id=="profile"?4096:16000000))
          throw new IOException("Cần kiểm tra thủ công "+path);
        return Hash(File.ReadAllBytes(path));
      }
      int i=Option(id);
      if(i>=5){
        if(test)return mockMotion[i-5].ToString();
        int v;
        if(!GetSPI(i==5?0x1042u:0x26u,0,out v,0))throw new IOException(Labels[i]);
        return v==0?"0":"1";
      }
      using(var k=Registry.CurrentUser.OpenSubKey(regRoot+Values[i][0])){
        if(k==null || k.GetValue(Values[i][1])==null)return null;
        if(k.GetValueKind(Values[i][1])!=RegistryValueKind.DWord)throw new IOException("Kiểu giá trị khác dự kiến. "+Labels[i]);
        return k.GetValue(Values[i][1]).ToString();
      }
    }
    void Configure(string id,string value){
      if(id=="verb"||id=="command"){
        string path=VerbPath(id);
        if(value!=null){
          using(var k=Registry.CurrentUser.CreateSubKey(path))k.SetValue("",value,RegistryValueKind.String);
        }else{
          bool empty;
          using(var k=Registry.CurrentUser.OpenSubKey(path,true)){
            if(k==null)return;
            k.DeleteValue("",false);empty=k.ValueCount==0 && k.SubKeyCount==0;
          }
          if(empty)Registry.CurrentUser.DeleteSubKey(path,false);
        }
        return;
      }
      int i=Option(id);
      if(i>=5){
        if(value!="0"&&value!="1")throw new InvalidDataException();
        int n=int.Parse(value);
        if(test)mockMotion[i-5]=n;
        else if(!SetSPI(i==5?0x1043u:0x25u,i==6?(uint)n:0,new IntPtr(i==5?n:0),3))throw new IOException(Labels[i]);
        return;
      }
      using(var k=Registry.CurrentUser.CreateSubKey(regRoot+Values[i][0])){
        if(value==null)k.DeleteValue(Values[i][1],false);
        else k.SetValue(Values[i][1],int.Parse(value),RegistryValueKind.DWord);
      }
    }
    static void Atomic(string path,byte[] bytes,bool replace){
      Directory.CreateDirectory(Path.GetDirectoryName(path));
      string temp=path+"."+Guid.NewGuid().ToString("N")+".part";
      try{
        using(var f=new FileStream(temp,FileMode.CreateNew,FileAccess.Write,FileShare.None)){
          f.Write(bytes,0,bytes.Length);f.Flush(true);
        }
        if(replace) File.Replace(temp,path,null);
        else File.Move(temp,path);
      }finally{if(File.Exists(temp))File.Delete(temp);}
    }
    byte[] Link(bool native){
      string temp=Path.Combine(root,Guid.NewGuid().ToString("N")+".lnk");
      dynamic shell=Activator.CreateInstance(Type.GetTypeFromProgID("WScript.Shell"));
      try {
        dynamic link=shell.CreateShortcut(temp);
        link.TargetPath=Files["shell"];
        link.Arguments=native?"--native-alt-tab":"";
        link.WorkingDirectory=root;
        link.Description="Aether Smoke Desktop";
        link.Save();
        return File.ReadAllBytes(temp);
      } finally {if(File.Exists(temp))File.Delete(temp);Marshal.FinalReleaseComObject(shell);}
    }
    public static string Profile(int preset,int motion){
      if(preset<0||preset>2||motion<0||motion>2)throw new ArgumentException();
      return Json.Serialize(new{preset,motion,widgets=true,magnify=preset!=1,compact=preset==1});
    }
    static string Target(int i){return i==4?"1":"0";}
    public string Preview(int preset,int motion,bool[] options,bool login,bool native){
      Preflight(false);
      foreach(var kv in Files)if(kv.Key!="profile" && kv.Key!="lite" && (kv.Key!="login"||login) && Current(kv.Key)!=null)
        throw new IOException("Tên đã có, giữ nguyên tệp "+kv.Value);
      var lines=new List<string>{root,"Start Menu   ·   Aether Smoke",
        "Alt+Tab   ·   "+(native?"Windows":"Aether"),"Tự mở Desktop sau đăng nhập   ·   "+(login?"Có":"Không")};
      if(Current("profile")!=null)lines.Add("Sao lưu hồ sơ Desktop hiện có.");
      if(options[7]){
        using(var k=Registry.CurrentUser.OpenSubKey(VerbPath("verb"))){
          if(k!=null)throw new IOException("Mục Aether Files đã có trong menu thư mục.");
        }
        lines.Add(Labels[7]);
      }
      for(int i=0;i<7;i++)if(options[i])
        lines.Add(Labels[i]+"     "+(Current("w"+i)??"mặc định")+"   →   "+Target(i));
      lines.Add("Ctrl+Alt+F10 trả lại taskbar. Chạy lại bộ cài để hoàn tác.");
      return string.Join("\r\n",lines);
    }
    public void Install(int preset,int motion,bool[] options,bool login,bool native,int failAfter=-1){
      Preview(preset,motion,options,login,native);
      Directory.CreateDirectory(root);
      var data=new Dictionary<string,byte[]>{
        {"bar",Resource("bar")},{"shell",Resource("shell")},{"app",Resource("app")},
        {"profile",Encoding.UTF8.GetBytes(Profile(preset,motion))},
        {"menu",Link(native)}};
      if(login)data.Add("login",Link(native));
      var record=new Record{Version=Version,Changes=new List<Change>()};
      foreach(var kv in data){
        var before=Current(kv.Key);
        if(before!=null){
          if(kv.Key!="profile")throw new IOException("Tệp đã tồn tại.");
          before=Convert.ToBase64String(File.ReadAllBytes(Files[kv.Key]));
        }
        record.Changes.Add(new Change{Id=kv.Key,Before=before,After=Hash(kv.Value)});
      }
      if(options[7]){
        record.Changes.Add(new Change{Id="verb",After=Words.Say("Mở bằng Aether Files")});
        record.Changes.Add(new Change{Id="command",After="\""+Files["bar"]+"\" \"--folder=%1\""});
      }
      for(int i=0;i<7;i++)if(options[i]){
        string key="w"+i,before=Current(key);
        if(before!=Target(i))record.Changes.Add(new Change{Id=key,Before=before,After=Target(i)});
      }
      // Write ahead. Recovery compares each value with the exact value we installed.
      Atomic(Journal,Encoding.UTF8.GetBytes(Json.Serialize(record)),false);
      try{
        int n=0;
        foreach(var c in record.Changes){
          bool file=data.ContainsKey(c.Id);
          string prev=file&&c.Before!=null?Hash(Convert.FromBase64String(c.Before)):c.Before;
          if(Current(c.Id)!=prev)throw new IOException("Đã thay đổi trong lúc cài. "+c.Id);
          if(file)Atomic(Files[c.Id],data[c.Id],prev!=null);
          else Configure(c.Id,c.After);
          if(Current(c.Id)!=c.After)throw new IOException("Không thể xác minh "+c.Id);
          if(++n==failAfter)throw new IOException("fixture interruption");
        }
      }catch{Restore();throw;}
    }
    // The upgrade changes exactly the program files. Keep the installation
    // journal, including the original rollback values, until all are verified.
    static readonly string[] Programs={"bar","shell","app"};
    // Up to 1.8 there were two of them. The third comes as a new file, and going
    // back takes it away again.
    static bool Newcomer(string id){return id=="app";}
    string Marker {get{return Path.Combine(root,"upgrade-v1.json");}}
    public bool Pending {get{return File.Exists(Marker);}}
    string Backup(string id){return Files[id]+".upgrade-prev";}
    Record Read(string path){
      Check(home);Check(root);Check(path);
      if(new FileInfo(path).Length>65536)throw new InvalidDataException();
      var r=Json.Deserialize<Record>(File.ReadAllText(path));
      if(r==null||r.Changes==null||r.Changes.Any(c=>c==null||String.IsNullOrWhiteSpace(c.Id))||
         r.Changes.Select(c=>c.Id).Distinct().Count()!=r.Changes.Count)throw new InvalidDataException();
      return r;
    }
    public string InstalledVersion{get{return Read(Journal).Version;}}
    static bool SupportedUpgrade(string from){
      return (from=="0.28.0"||from=="0.29.0"||from=="0.30.0"||from=="0.31.0"||from=="0.32.0"||from=="0.32.1"||from=="0.33.0"||from=="0.34.0"||from=="0.35.0"||from=="0.36.0"||from=="0.37.0"||from=="0.38.0"||from=="0.39.0"||from=="1.0.0"||from=="1.1.0"||from=="1.2.0"||from=="1.3.0"||from=="1.4.0"||from=="1.5.0"||from=="1.6.0"||from=="1.7.0"||from=="1.8.0"||from=="1.9.0") && from!=Version;
    }
    public bool CanUpgrade{get{return Installed && !Pending && SupportedUpgrade(InstalledVersion);}}
    string OldHash(string id){
      var f=Backup(id);Check(f);
      if(!File.Exists(f))return null;
      if(new FileInfo(f).Length>16000000)throw new IOException(f);
      return Hash(File.ReadAllBytes(f));
    }
    public void Upgrade(int interrupt=0){
      Preflight(true);
      if(!CanUpgrade)throw new IOException("Không có bản cài tương thích để nâng cấp.");
      if(new DriveInfo(Path.GetPathRoot(root)).AvailableFreeSpace<32*1024*1024)
        throw new IOException("Cần 32 MiB trống để sao lưu tệp chương trình.");
      var old=Read(Journal);
      var plan=new Record{Version=Version,Changes=new List<Change>()};
      string before=Hash(File.ReadAllBytes(Journal));
      foreach(string id in Programs){
        var c=old.Changes.SingleOrDefault(x=>x.Id==id);
        if(c==null&&Newcomer(id)){
          if(Current(id)!=null||OldHash(id)!=null||Directory.Exists(Files[id])||Directory.Exists(Backup(id)))
            throw new IOException("Tên đã có, giữ nguyên tệp "+Files[id]);
          plan.Changes.Add(new Change{Id=id,After=Hash(Resource(id))});
          continue;
        }
        if(c==null||c.Before!=null||c.After==null||Current(id)!=c.After||OldHash(id)!=null||Directory.Exists(Backup(id)))
          throw new IOException("Tệp đã thay đổi hoặc có bản sao lưu. Giữ nguyên "+Files[id]);
        plan.Changes.Add(new Change{Id=id,Before=c.After,After=Hash(Resource(id))});
      }
      var menu=old.Changes.Single(x=>x.Id=="menu");
      if(menu.After==null||Current("menu")!=menu.After)throw new IOException("Kiểm tra lối tắt "+Files["menu"]);
      Atomic(Marker,Encoding.UTF8.GetBytes(Json.Serialize(plan)),false);
      try{
        int count=0;
        foreach(var c in plan.Changes){
          if(c.Before==null){
            if(Current(c.Id)!=null)throw new IOException(c.Id);
            Atomic(Files[c.Id],Resource(c.Id),false);
            if(Current(c.Id)!=c.After)throw new IOException(c.Id);
            old.Changes.Insert(0,new Change{Id=c.Id,After=c.After});
            if(test && ++count==interrupt)return;
            continue;
          }
          var bytes=File.ReadAllBytes(Files[c.Id]);
          if(Hash(bytes)!=c.Before)throw new IOException(c.Id);
          Atomic(Backup(c.Id),bytes,false);
          if(OldHash(c.Id)!=c.Before||Current(c.Id)!=c.Before)throw new IOException(c.Id);
          Atomic(Files[c.Id],Resource(c.Id),true);
          if(Current(c.Id)!=c.After)throw new IOException(c.Id);
          old.Changes.Single(x=>x.Id==c.Id).After=c.After;
          if(test && ++count==interrupt)return; // simulate a process exit
        }
        if(Hash(File.ReadAllBytes(Journal))!=before)throw new IOException("Bản ghi đã thay đổi.");
        old.Version=Version;
        Atomic(Journal,Encoding.UTF8.GetBytes(Json.Serialize(old)),true);
        if(test && interrupt==Programs.Length+1)return;
      }catch{FinishUpgrade();throw;}
      FinishUpgrade();
    }
    // Only the very shortcut that setup has made. One that was changed belongs to the user.
    void RetireLite(Record installed){
      var c=installed.Changes.SingleOrDefault(x=>x.Id=="lite");
      if(c!=null&&c.Before==null&&c.After!=null&&Current("lite")==c.After)File.Delete(Files["lite"]);
    }
    public string FinishUpgrade(){
      Preflight(true);
      var plan=Read(Marker);
      var installed=Read(Journal);
      bool committed=installed.Version==Version;
      if(plan.Version!=Version||(!committed && !SupportedUpgrade(installed.Version))||
         !plan.Changes.Select(c=>c.Id).SequenceEqual(Programs))
        throw new InvalidDataException("Cần bộ cài nâng cấp tương ứng.");
      foreach(var c in plan.Changes){
        var original=installed.Changes.SingleOrDefault(x=>x.Id==c.Id);
        string backup=OldHash(c.Id),current=Current(c.Id);
        if(c.Before==null){
          if(!Newcomer(c.Id)||c.After!=Hash(Resource(c.Id))||backup!=null||
             (committed?original==null||original.After!=c.After||current!=c.After
                       :original!=null||(current!=null&&current!=c.After)))
            throw new IOException("Giữ nguyên tệp đã thay đổi. "+Files[c.Id]);
          continue;
        }
        if(original==null)throw new InvalidDataException("Cần bộ cài nâng cấp tương ứng.");
        if(c.Before==null||c.After!=Hash(Resource(c.Id))||original.After!=(committed?c.After:c.Before)||
           (backup!=null && backup!=c.Before) || (committed && current!=c.After)||
           (!committed && current!=c.Before && (current!=c.After || backup!=c.Before)))
          throw new IOException("Giữ nguyên tệp đã thay đổi. "+Files[c.Id]);
      }
      foreach(var c in plan.Changes){
        if(c.Before==null){
          if(!committed && Current(c.Id)==c.After)File.Delete(Files[c.Id]);
          if(Current(c.Id)!=(committed?c.After:null))throw new IOException(c.Id);
          continue;
        }
        if(!committed && Current(c.Id)!=c.Before){
          var bytes=File.ReadAllBytes(Backup(c.Id));
          if(Hash(bytes)!=c.Before||Current(c.Id)!=c.After)throw new IOException(c.Id);
          Atomic(Files[c.Id],bytes,true);
        }
        if(Current(c.Id)!=(committed?c.After:c.Before))throw new IOException(c.Id);
        if(OldHash(c.Id)==c.Before)File.Delete(Backup(c.Id));
      }
      if(committed)RetireLite(installed);
      File.Delete(Marker);
      return committed?"Đã hoàn tất nâng cấp lên "+Version:"Đã phục hồi phiên bản "+installed.Version;
    }
    public string Restore(){
      Preflight(true);
      if(!Installed)throw new IOException("Không tìm thấy bản ghi.");
      if(Pending)throw new IOException("Cần hoàn tất phục hồi nâng cấp trước.");
      var record=Read(Journal);
      if(record.Version!=Version)throw new IOException("Dùng bộ cài phiên bản "+record.Version);
      var kept=new List<string>();
      foreach(Change c in record.Changes.AsEnumerable().Reverse()){
        string cur=Current(c.Id);
        if(cur!=c.After){
          string orig=c.Id=="profile"&&c.Before!=null?Hash(Convert.FromBase64String(c.Before)):c.Before;
          if(cur!=orig){
            kept.Add(Files.ContainsKey(c.Id)?Files[c.Id]:c.Id=="command"||c.Id=="verb"?Verb:Labels[Option(c.Id)]);
            if(c.Id=="profile"&&c.Before!=null){
              string backup=Files["profile"]+".before-"+Guid.NewGuid().ToString("N")+".bak";
              Atomic(backup,Convert.FromBase64String(c.Before),false);
              kept.Add(backup);
            }
          }
          continue;
        }
        if(Files.ContainsKey(c.Id)){
          if(c.Before==null)File.Delete(Files[c.Id]);
          else if(c.Id=="profile")Atomic(Files[c.Id],Convert.FromBase64String(c.Before),true);
          else throw new InvalidDataException();
        }else{
          Configure(c.Id,c.Before);
          if(Current(c.Id)!=c.Before)throw new IOException("Chưa khôi phục được "+c.Id);
        }
      }
      File.Delete(Journal);
      // Names of files, which only the search needed.
      foreach(string f in new[]{"names-a.bin","names-b.bin"})try{File.Delete(Path.Combine(home,f));}catch(IOException){}
      Unregister();
      if(!Directory.EnumerateFileSystemEntries(root).Any())Directory.Delete(root);
      return kept.Count==0?"Đã khôi phục cấu hình và gỡ Core.":"Đã giữ các mục thay đổi sau khi cài\r\n"+string.Join("\r\n",kept);
    }
    static void Assert(bool ok){if(!ok)throw new Exception("fixture mismatch");}
    public static void Test(){
      var tmp=Path.Combine(Path.GetTempPath(),"AetherSetup-"+Guid.NewGuid().ToString("N"));
      var s=new Engine(tmp);
      var opt=Enumerable.Repeat(true,8).ToArray();
      try{
        Directory.CreateDirectory(s.home);
        File.WriteAllText(s.Files["profile"],"{}");
        s.Configure("w0","1");
        s.Preview(2,1,opt,true,true);
        Assert(!s.Installed && s.Current("w0")=="1");
        try{s.Install(2,1,opt,true,true,10);throw new Exception("missed fault");}
        catch(IOException err){Assert(err.Message=="fixture interruption");}
        Assert(!s.Installed && s.Current("w0")=="1" && s.Current("w1")==null && File.ReadAllText(s.Files["profile"])=="{}");
        s.Install(1,2,opt,true,false);
        s.Register();s.Register();
        Assert(File.Exists(s.Keeper));
        using(var k=Registry.CurrentUser.OpenSubKey(s.regRoot+Listed))Assert((string)k.GetValue("DisplayVersion")==Version && ((string)k.GetValue("UninstallString")).Contains(s.Keeper));
        Assert(s.Current("command").EndsWith("\"--folder=%1\""));
        Assert(s.Installed && s.Current("w5")=="0" && s.Current("w4")=="1" && File.Exists(s.Files["login"]));
        File.WriteAllText(s.Files["profile"],Profile(0,1));s.Configure("w0","2");
        // Simulate 0.28 package bytes with user changes after install.
        var old=s.Read(s.Journal);
        old.Version="0.28.0";
        foreach(var id in Programs.Where(i=>!Newcomer(i))){
          File.WriteAllText(s.Files[id],"fixture "+id);
          old.Changes.Single(c=>c.Id==id).After=s.Current(id);
        }
        // It had no third program.
        File.Delete(s.Files["app"]);old.Changes.RemoveAll(c=>c.Id=="app");
        File.WriteAllText(s.Files["lite"],"shortcut of 1.5");
        old.Changes.Add(new Change{Id="lite",After=s.Current("lite")});
        Atomic(s.Journal,Encoding.UTF8.GetBytes(Json.Serialize(old)),true);
        string profile=s.Current("profile"),link=s.Current("login");
        // A file of that name which is not ours stays, and nothing is changed.
        File.WriteAllText(s.Files["app"],"of the user");
        try{s.Upgrade();throw new Exception("missed file of the user");}catch(IOException){}
        Assert(!s.Pending && File.ReadAllText(s.Files["app"])=="of the user" && File.ReadAllText(s.Files["bar"])=="fixture bar");
        File.Delete(s.Files["app"]);
        foreach(int stage in new[]{1,2,3}){
          s.Upgrade(stage);
          Assert(s.Pending);
          if(stage==1){
            File.WriteAllText(s.Files["bar"],"user change");
            try{s.FinishUpgrade();throw new Exception("missed user change");}catch(IOException){}
            Assert(s.Pending && File.ReadAllText(s.Files["bar"])=="user change");
            Atomic(s.Files["bar"],Resource("bar"),true);
          }
          if(stage==3){
            File.WriteAllText(s.Files["app"],"user change");
            try{s.FinishUpgrade();throw new Exception("missed user change");}catch(IOException){}
            Assert(s.Pending && File.ReadAllText(s.Files["app"])=="user change");
            Atomic(s.Files["app"],Resource("app"),true);
          }
          s.FinishUpgrade();
          Assert(!s.Pending && s.CanUpgrade && s.Current("lite")!=null && s.Current("app")==null && Programs.Where(i=>!Newcomer(i)).All(id=>File.ReadAllText(s.Files[id])=="fixture "+id && !File.Exists(s.Backup(id))));
        }
        s.Upgrade(4);Assert(s.Pending && s.InstalledVersion==Version && s.Current("lite")!=null);
        s.FinishUpgrade();
        Assert(s.Current("lite")==null);
        Assert(!s.Pending && Programs.All(id=>s.Current(id)==Hash(Resource(id)) && !File.Exists(s.Backup(id))));
        Assert(s.Current("profile")==profile && s.Current("login")==link && s.Current("w0")=="2");
        string kept=s.Restore();
        Assert(kept.Contains("desktop-v1.json")&&s.Current("w0")=="2"&&s.Current("w1")==null&&s.Current("w5")=="1"&&!File.Exists(s.Files["login"]));
        Assert(s.Current("command")==null && s.Current("verb")==null);
        Assert(!File.Exists(s.Keeper) && !Directory.Exists(s.root) && Registry.CurrentUser.OpenSubKey(s.regRoot+Listed)==null);
        var backup=Directory.GetFiles(s.home,"desktop-v1.json.before-*.bak").Single();
        Assert(File.ReadAllText(backup)=="{}");File.Delete(backup);
        s.Install(0,1,new bool[8],false,true);
        Assert(!File.Exists(s.Files["login"]));
        s.Restore();
        Assert(!s.Installed && Programs.All(id=>!File.Exists(s.Files[id])));
        File.Delete(s.Files["profile"]);
        Directory.Delete(s.home);
        Directory.Delete(tmp);
      }finally{
        Registry.CurrentUser.DeleteSubKeyTree(s.regRoot.TrimEnd('\\'),false);
      }
    }
  }
}

using System;
using System.IO;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Media;
using System.Windows.Media.Animation;
using System.Windows.Media.Imaging;
using System.Windows.Markup;
using System.Linq;
using System.Threading;
using System.Diagnostics;
using System.Collections.Generic;
using System.Reflection;

namespace Aether {
 class Wizard {
    Window w;
    Engine engine;
    Button next,back;
    CheckBox login,native;
    List<CheckBox> options=new List<CheckBox>();
    string[] ids={"Mist","Calm","Ember"};
    int preset,step;
    bool working,guided;
    int motion {get{return Get<RadioButton>("Still").IsChecked==true?0:Get<RadioButton>("Eco").IsChecked==true?2:1;}}
    bool[] selection {get{return options.Select(c=>c.IsChecked==true).ToArray();}}
    T Get<T>(string name) where T:class{return (T)w.FindName(name);}
    void Text(string id,string value){Get<TextBlock>(id).Text=Words.Say(value);}
    // The texts of the page itself.
    static void Translate(DependencyObject at){
        var text=at as TextBlock;var holder=at as ContentControl;var window=at as Window;
        if(text!=null){if(text.Text!="")text.Text=Words.Say(text.Text);}
        else if(holder!=null&&holder.Content is string)holder.Content=Words.Say((string)holder.Content);
        if(window!=null)window.Title=Words.Say(window.Title);
        string name=System.Windows.Automation.AutomationProperties.GetName(at);
        if(!string.IsNullOrEmpty(name))System.Windows.Automation.AutomationProperties.SetName(at,Words.Say(name));
        foreach(var child in LogicalTreeHelper.GetChildren(at).OfType<DependencyObject>().ToArray())Translate(child);
    }
    // What is still in Vietnamese on the page, for the test.
    static IEnumerable<string> Left(DependencyObject at){
        var text=at as TextBlock;var holder=at as ContentControl;var window=at as Window;
        foreach(var s in new[]{text==null?null:text.Text,holder==null?null:holder.Content as string,window==null?null:window.Title})if(Words.Foreign(s))yield return s;
        foreach(var child in LogicalTreeHelper.GetChildren(at).OfType<DependencyObject>())foreach(var s in Left(child))yield return s;
    }
    void Pick(int index){
        preset=index;
        var image=new BitmapImage();
        using(var s=new MemoryStream(Engine.Resource(ids[index]))){
            image.BeginInit(); image.CacheOption=BitmapCacheOption.OnLoad; image.StreamSource=s; image.EndInit();
        }
        image.Freeze();
        Get<Border>("Scene").Background=new ImageBrush(image){Stretch=Stretch.UniformToFill};
    }
    // 0 install, 1 options, 3 remove, 4 ready, 5 removed, 6 upgrade, 7 repair, 8 already there.
    void Show(int n){
        step=n;
        Get<Border>("Tweaks").Visibility=n==1?Visibility.Visible:Visibility.Collapsed;
        Text("Heading",new[]{"Aether Smoke","Tùy chọn","","Gỡ Aether?","Đã cài xong","Đã gỡ xong","Có bản mới","Lần nâng cấp trước chưa xong","Aether đã có trên máy"}[n]);
        Text("Caption",new[]{"Chỉ cài cho tài khoản này. Ctrl+Alt+F10 luôn đưa bạn về Windows.",
            "Mọi mục Windows đều trả lại được khi gỡ.","",
            "Các tùy chọn Windows trở lại như trước. Tệp và không gian của bạn vẫn còn.",
            "Ctrl+Alt+F10 luôn đưa bạn về Windows.",
            "Có thể cần đăng nhập lại để thấy mọi thay đổi.",
            "Không gian và tùy chọn của bạn giữ nguyên.",
            "Bấm một lần để kiểm tra và hoàn tất.",
            "Mở để dùng, hoặc gỡ khỏi tài khoản này."}[n]);
        if((n==0||n==3||n==6)&&engine.Running)Text("Caption","Aether đang mở sẽ được đóng trước.");
        next.Content=Words.Say(new[]{"Cài đặt","Cài đặt","","Gỡ","Mở Aether","Đóng","Nâng cấp","Kiểm tra và xử lý","Mở Aether"}[n]);
        back.Content=Words.Say(new[]{"Tùy chọn","Quay lại","","Hủy","Để sau","","Để sau","Hủy","Gỡ"}[n]);
        back.Visibility=n==5?Visibility.Collapsed:Visibility.Visible;
    }
    void Open(){
        Process.Start(new ProcessStartInfo(engine.Files["menu"]){UseShellExecute=true});
        w.DialogResult=true;
    }
    // The work is done beside the window, so it never stands still.
    void Work(string doing,Action job,Action then){
        working=true;next.IsEnabled=back.IsEnabled=false;
        Text("Heading",doing);Text("Caption","");
        Get<Border>("Tweaks").Visibility=Visibility.Collapsed;
        var busy=Get<Border>("Busy");busy.Visibility=Visibility.Visible;
        busy.RenderTransform.BeginAnimation(TranslateTransform.XProperty,new DoubleAnimation(0,620,TimeSpan.FromSeconds(1.1)){AutoReverse=true,RepeatBehavior=RepeatBehavior.Forever});
        int from=step;
        var thread=new Thread(delegate(){
            Exception error=null;
            try{engine.Leave();job();}catch(Exception e){error=e;}
            w.Dispatcher.BeginInvoke(new Action(delegate{
                working=false;next.IsEnabled=back.IsEnabled=true;
                busy.RenderTransform.BeginAnimation(TranslateTransform.XProperty,null);busy.Visibility=Visibility.Hidden;
                if(error==null)try{then();return;}catch(Exception e){error=e;}
                Show(engine.Pending?7:from);Text("Caption",error.Message);
            }));
        });
        thread.SetApartmentState(ApartmentState.STA);thread.Start();
    }
    // Shown by AME Wizard, the desktop is not opened in the middle of its work.
    void Ready(){if(guided)Show(4);else Open();}
    void Advance(){
        if(step==0||step==1){
            int scene=preset,pace=motion;var chosen=selection;bool begin=login.IsChecked==true,keep=native.IsChecked==true;
            Work("Đang cài",delegate{engine.Install(scene,pace,chosen,begin,keep);engine.Register();},Ready);
        }else if(step==6)Work("Đang nâng cấp",delegate{engine.Upgrade();engine.Register();},Ready);
        else if(step==7)Work("Đang kiểm tra",delegate{engine.FinishUpgrade();if(!engine.CanUpgrade)engine.Register();},delegate{Show(engine.CanUpgrade?6:4);});
        else if(step==3){
            string result="";
            Work("Đang gỡ",delegate{result=engine.Restore();},delegate{Show(5);if(result.Contains("\r\n"))Text("Caption",result);});
        }else if(step==4||step==8)try{Open();}catch(Exception e){Text("Caption",e.Message);}
        else w.DialogResult=true;
    }
    Wizard(Engine e):this(e,false){}
    Wizard(Engine e,bool remove){
        engine=e;
        using(var f=new MemoryStream(Engine.Resource("wizard")))w=(Window)XamlReader.Load(f);
        Translate(w);
        next=Get<Button>("Next"); back=Get<Button>("Back"); login=Get<CheckBox>("Login");native=Get<CheckBox>("Native");
        foreach(string label in Engine.Labels){
           var c=new CheckBox{Content=Words.Say(label)}; options.Add(c);Get<StackPanel>("WindowsOptions").Children.Add(c);
        }
        for(int i=0;i<3;i++){int j=i;Get<RadioButton>(ids[i]).Checked+=delegate{Pick(j);};}
        next.Click+=delegate{Advance();};
        back.Click+=delegate{
            if(step==0)Show(1);else if(step==1)Show(0);else if(step==8)Show(3);
            else w.DialogResult=step==4;
        };
        Get<Button>("Shut").Click+=delegate{w.DialogResult=step==4||step==5;};
        w.PreviewKeyDown+=delegate(object o,KeyEventArgs k){if(k.Key==Key.Escape&&!working)w.DialogResult=step==4||step==5;};
        w.Closing+=delegate(object o,System.ComponentModel.CancelEventArgs k){if(working)k.Cancel=true;};
        w.MouseLeftButtonDown+=delegate{try{w.DragMove();}catch(InvalidOperationException){}};
        w.Loaded+=delegate{Get<Border>("Page").BeginAnimation(UIElement.OpacityProperty,new DoubleAnimation(0,1,TimeSpan.FromMilliseconds(220)));next.Focus();};
        Text("Foot",Engine.Version);
        Pick(0);Show(engine.Pending?7:engine.CanUpgrade&&!remove?6:!engine.Installed?0:remove?3:8);
    }
    void FromPlaybook(string mode){
        guided=mode=="--adaptive"||mode=="--still"||mode=="--eco";
        Get<RadioButton>(mode=="--still"?"Still":mode=="--eco"?"Eco":"Live").IsChecked=true;
    }
    void Snapshot(string file){
        var page=(Border)w.Content;
        page.Width=900;page.Height=562;
        page.Measure(new Size(900,562));page.Arrange(new Rect(0,0,900,562));page.UpdateLayout();
        var bitmap=new RenderTargetBitmap(1350,843,144,144,PixelFormats.Pbgra32);
        bitmap.Render(page);
        var png=new PngBitmapEncoder();
        png.Frames.Add(BitmapFrame.Create(bitmap));
        using(var f=File.Create(file))png.Save(f);
    }
    [STAThread] static int Main(string[] args){
        bool test=args.Length==1 && args[0]=="--self-test";
        try{
            if(test){
                Engine.Test();
                var fixture=new Wizard(new Engine(Path.Combine(Path.GetTempPath(),Guid.NewGuid().ToString())));
                fixture.Snapshot("setup.png");
                foreach(var arg in new[]{"--adaptive","--still","--eco"}){
                    fixture.FromPlaybook(arg);
                    if(fixture.motion!=(arg=="--adaptive"?1:arg=="--still"?0:2)||!fixture.guided)throw new InvalidOperationException("mode");
                }
                fixture.Pick(2);fixture.Show(1);fixture.Snapshot("options.png");
                Words.English=true;
                var other=new Wizard(new Engine(Path.Combine(Path.GetTempPath(),Guid.NewGuid().ToString())));
                other.Snapshot("setup-en.png");
                // Page 6 is about a version that is installed. The upgrade test draws it.
                foreach(int page in new[]{0,1,3,4,5,7,8}){
                    other.Show(page);
                    if(page==1)other.Snapshot("options-en.png");
                    if(page==3)other.Snapshot("remove-en.png");
                    var left=Left(other.w).ToArray();
                    if(left.Length>0)throw new InvalidOperationException("not in English: "+string.Join(" | ",left));
                }
                Words.English=false;
                File.WriteAllText("setup-test.txt","PASS resource, preflight, one page to install, 7 pages in English, listed in Windows, file and link install, isolated HKCU fixture, simulated SPI, failure rollback, change preservation, simulated 0.28 upgrade with interruptions at stages 1/2/3, drift protection and removal.");
                return 0;
            }
            if(args.Length==1 && args[0]=="--self-test-away"){
                string me=typeof(Engine).Assembly.Location;
                Engine.Away(me);
                return !File.Exists(me) && Engine.Resource("shell").Length>0?0:1;
            }
            bool first,remove=args.Contains("--uninstall");
            // A folder that someone stands in cannot be removed.
            Environment.CurrentDirectory=Path.GetTempPath();
            using(var mutex=new Mutex(true,@"Local\Aether.Smoke.Setup",out first)){
                if(!first)return 2;
                if(!Environment.UserInteractive || System.Security.Principal.WindowsIdentity.GetCurrent().IsSystem)return 1;
                Words.Begin();
                var ui=new Wizard(new Engine(),remove);
                ui.FromPlaybook(args.FirstOrDefault());
                return ui.w.ShowDialog()==true || ui.step==4?0:2;
            }
        }catch(Exception e){
            if(test) File.WriteAllText("setup-test.txt",e.ToString());
            else MessageBox.Show(Words.Say(e.Message),"Aether Smoke");
            return 1;
        }
    }
 }
}
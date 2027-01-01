// Use the actual per-release engines in their temporary filesystem mode.
// No integration options or host shortcuts are enabled.
using System;
using System.IO;
using System.Linq;
using System.Reflection;
using System.Collections.Generic;

class UpgradeTest {
    static void Assert(bool ok) {
        if(!ok) throw new InvalidDataException("Cross-version upgrade fixture failed");
    }
    static object Call(object engine, string method, params object[] args) {
        return engine.GetType().GetMethod(method).Invoke(engine, args);
    }
    static object Create(Assembly assembly, string root) {
        return Activator.CreateInstance(assembly.GetType("Aether.Engine", true), new object[]{root});
    }
    [STAThread] static int Main(string[] args) {
        try { Run(args); return 0; }
        catch(Exception e) { Console.Error.WriteLine(e);return 1; }
    }
    static void Run(string[] args) {
        var oldRelease=Assembly.Load(File.ReadAllBytes(args[0]));
        var nextRelease=Assembly.Load(File.ReadAllBytes(args[1]));
        string root=Path.GetFullPath(args[2]);
        Assert(!Directory.Exists(root));
        Directory.CreateDirectory(root);
        var original=Create(oldRelease,root);
        Call(original,"Install",2,2,new bool[8],true,false,-1);
        var engine=Create(nextRelease,root);
        var type=engine.GetType();
        Assert((bool)type.GetProperty("CanUpgrade").GetValue(engine));
        var files=(Dictionary<string,string>)type.GetField("Files").GetValue(engine);
        Assert(files.Values.All(p=>Path.GetFullPath(p).StartsWith(root+Path.DirectorySeparatorChar)));
        var journal=(string)type.GetProperty("Journal").GetValue(engine);
        var wizard=nextRelease.GetType("Aether.Wizard");
        const BindingFlags hidden=BindingFlags.Instance | BindingFlags.NonPublic;
        var ui=Activator.CreateInstance(wizard,hidden,null,new[]{engine},null);
        Assert((int)wizard.GetField("step",hidden).GetValue(ui)==6);
        wizard.GetMethod("Snapshot",hidden).Invoke(ui,new object[]{args[3]});
        // Up to 1.5 there was a second shortcut. The upgrade takes it away at its end.
        var before=files.Where(k=>File.Exists(k.Value)).ToDictionary(k=>k.Key,k=>File.ReadAllBytes(k.Value));
        // Up to 1.8 there was no third program.
        Assert(files.Keys.All(k=>k=="lite"||k=="app"||before.ContainsKey(k)));
        for(int stage=1;stage<=3;stage++){
            Call(engine,"Upgrade",stage);
            var restart=Activator.CreateInstance(wizard,hidden,null,new[]{Create(nextRelease,root)},null);
            Assert((int)wizard.GetField("step",hidden).GetValue(restart)==7);
            Call(Create(nextRelease,root),"FinishUpgrade");
            Assert(before.All(f=>f.Value.SequenceEqual(File.ReadAllBytes(files[f.Key]))));
            Assert(File.Exists(files["app"])==before.ContainsKey("app"));
        }
        Call(engine,"Upgrade",0);
        Assert(!File.Exists(files["lite"]));
        foreach(var kv in files.Where(k=>k.Key!="lite")) {
            var expected=kv.Key=="bar" || kv.Key=="shell" || kv.Key=="app"
                ?(byte[])type.GetMethod("Resource").Invoke(null,new object[]{kv.Key})
                :before[kv.Key];
            Assert(expected.SequenceEqual(File.ReadAllBytes(kv.Value)));
        }
        Assert((string)type.GetProperty("InstalledVersion").GetValue(engine)==nextRelease.GetName().Version.ToString(3));
        Call(engine,"Restore");
        Assert(!File.Exists(journal) && files.Values.All(p=>!File.Exists(p)));
        Console.WriteLine("PASS {0} -> {1}, actual setup engines, rollback at binary 1, 2 and 3, normal upgrade, one shortcut, unchanged profile, removal",oldRelease.GetName().Version,nextRelease.GetName().Version);
    }
}

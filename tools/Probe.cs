// A program for the tests: heavy, with one window. The file "mode" beside it says
// what it does when somebody closes it: "ok", "refuse" or "lurk".
using System;
using System.IO;
using System.Windows.Forms;

class Probe : Form {
    static byte[] weight;
    [STAThread]
    static void Main() {
        weight=new byte[420<<20];
        for(int i=0;i<weight.Length;i+=4096)weight[i]=(byte)(i>>12|1);
        Application.Run(new Probe());
        GC.KeepAlive(weight);
    }
    Probe() {
        Text="Probe";StartPosition=FormStartPosition.Manual;Left=80;Top=80;Width=420;Height=300;
        FormClosing+=(s,e)=>{
            string mode=File.ReadAllText(Path.Combine(AppDomain.CurrentDomain.BaseDirectory,"mode")).Trim();
            if(mode!="ok")e.Cancel=true;
            if(mode=="lurk")Hide();
        };
    }
}

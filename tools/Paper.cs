// A window with something on it, for the test of places. Its name says which one it is,
// and each copy of the file is a program of its own.
using System;
using System.Drawing;
using System.IO;
using System.Windows.Forms;

class Paper : Form {
    [STAThread]
    static void Main() { Application.Run(new Paper()); }
    static string Me { get { return Path.GetFileNameWithoutExtension(Application.ExecutablePath); } }
    Paper() {
        int n=Me[Me.Length-1]-'0';
        Text=Me;StartPosition=FormStartPosition.Manual;Bounds=new Rectangle(40+n*30,40+n*20,360,260);
        ResizeRedraw=true;DoubleBuffered=true;
        // One that insists on its size, as some programs do.
        if(n==5)MinimumSize=new Size(900,500);
        Color[] ground={Color.White,Color.FromArgb(18,20,24),Color.FromArgb(232,226,214),Color.FromArgb(32,38,50)};
        Color[] ink={Color.Black,Color.Gainsboro,Color.SteelBlue,Color.LightSkyBlue};
        BackColor=ground[n%4];ForeColor=ink[n%4];
        Paint+=(s,e)=>{
            using(var big=new Font("Segoe UI",22))using(var small=new Font("Segoe UI",11))using(var b=new SolidBrush(ForeColor)){
                e.Graphics.DrawString(Me,big,b,24,18);
                for(int y=84;y<ClientSize.Height-20;y+=24)
                    e.Graphics.DrawString("Khói đá khô chảy tràn trên mặt bàn, dòng "+(y/24)+", rồi tan vào không khí.",small,b,26,y);
            }
        };
    }
}

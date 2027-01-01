"""Work with files in the panel, in a folder of its own. Part of replacement-test."""
import os,shutil,time
from pathlib import Path

def play(u,desk,bar,child,post,portal,wait,click,board,closed,cloud):
    from window_shot import stack
    root=Path('out/filetest').resolve();assert root.name=='filetest'
    if root.exists():shutil.rmtree(root)
    root.mkdir()
    for n in ('Alpha','Beta'):(root/n).mkdir()
    for n in ('một.txt','hai.txt','ba.txt'):(root/n).write_text(n,encoding='utf8')
    (root/'Alpha/trong.txt').write_text('x')
    names=lambda:sorted(p.name for p in root.iterdir())
    start=names()
    post(bar,0x802a,13);popup=portal('Files');time.sleep(1.1)
    at=lambda x,y:click(popup,*board(popup,x,y,760))
    row=lambda i,mark=False:at(234 if mark else 420,82+42*i)
    tool=lambda n:at(726-38*n,464)
    def key(k):post(popup,0x100,k);time.sleep(.12)
    def write(text):
        for ch in text:post(popup,0x102,ord(ch));time.sleep(.02)
    def shot(name):
        try:stack([(desk,None),cloud(popup)],Path(os.environ['AETHER_RESULTS'])/name)
        except Exception as e:print('no picture',e,flush=True)
    # Rows: Alpha, Beta, ba.txt, hai.txt, một.txt
    tool(1);time.sleep(.3);write('Mới tinh');time.sleep(.3);shot('name.png');key(13)
    wait(lambda:(root/'Mới tinh').is_dir());print('PASS a new folder with a name of its own',flush=True)
    time.sleep(.9)
    # Alpha, Beta, Mới tinh, ba, hai, một
    row(3,True);row(4,True);time.sleep(.4);shot('marked.png')
    tool(1);wait(lambda:not (root/'ba.txt').exists() and not (root/'hai.txt').exists())
    print('PASS two files in the bin',flush=True);time.sleep(.9)
    tool(2);wait(lambda:(root/'ba.txt').exists() and (root/'hai.txt').exists())
    assert (root/'ba.txt').read_text(encoding='utf8')=='ba.txt'
    print('PASS and out of it again',flush=True);time.sleep(.9)
    row(5,True);time.sleep(.2);key(113);time.sleep(.2);write('bốn?');key(13)
    wait(lambda:(root/'bốn.txt').exists());assert not (root/'một.txt').exists()
    print('PASS another name, the ending stays',flush=True);time.sleep(.9)
    # Delete over a row only shows what would go. Escape lets go of it.
    x,y=board(popup,420,82,760);post(popup,0x200,0,int(x)+(int(y)<<16));time.sleep(.2)
    key(46);time.sleep(.5);assert (root/'Alpha').exists();key(27)
    # Somebody else works in the same folder.
    (root/'từ ngoài.txt').write_text('x');time.sleep(1.8);shot('after.png')
    key(27);closed();assert child.is_running()
    # The panel is gone, what was done can still be taken back: the name, then the folder.
    post(bar,0x802a,13);popup=portal('Files');time.sleep(1.1)
    tool(2);wait(lambda:(root/'một.txt').exists());time.sleep(.9)
    (root/'từ ngoài.txt').unlink()
    print('PASS the panel closes, the way back stays',flush=True)
    key(27);closed();assert child.is_running()
    (root/'Mới tinh').rmdir();assert names()==start,names()
    print('PASS nothing else has changed',flush=True)

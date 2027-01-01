"""Cuts pieces out of a picture that Aether makes for this. Part of replacement-test.
The screen of the user is never read, and nothing goes to the clipboard."""
import json,time
from pathlib import Path
from PIL import Image
from reach_lane import Reader

def play(u,bar,child,post,portal,wait,closed,home):
    captures=home/'AetherSmoke/Captures';held=home/'AetherSmoke/stash-v1.bin';r=Reader()
    names=lambda h:[p['name'] for p in r.ask('list',h)['parts']]
    def editor():return u.FindWindowExW(None,None,'AetherSnip',None)
    def begin():
        post(bar,0x802a,11);h=wait(editor);time.sleep(.15);return h
    def at(h,m,x,y,k=0):post(h,m,k,(y<<16)|x)
    def drag(h,a,b):
        at(h,0x201,*a,1);at(h,0x200,(a[0]+b[0])//2,(a[1]+b[1])//2,1);at(h,0x200,*b,1);at(h,0x202,*b);time.sleep(.13)
        assert editor()
    def finish(h,k):post(h,0x100,k);wait(lambda:not editor())
    try:
        h=begin();at(h,0x201,88,300,1);at(h,0x200,390,530,1);finish(h,27);assert not captures.exists()
        print('PASS a cut that was given up leaves nothing',flush=True)
        h=begin();drag(h,(300,260),(492,344));post(h,0x100,82);time.sleep(.1);drag(h,(706,566),(198,254))
        post(h,0x100,32);drag(h,(243,277),(303,329));post(h,0x100,32);drag(h,(356,391),(398,420));post(h,0x100,8);finish(h,89)
        file,=captures.glob('*.png')
        with Image.open(file) as image:
            assert image.size==(508,312) and image.mode=='RGB',(image.size,image.mode)
            for y in range(312):
                for x in range(508):
                    right=(0,0,0) if 45<=x<105 and 23<=y<75 else (x%256,y%256,128)
                    assert image.getpixel((x,y))==right,(x,y)
        print('PASS drawn backwards, one part covered, one cover taken back, and every pixel is right',flush=True)
        # What was cut lies in the tray, and only the tray forgets it.
        h=portal('Keep');wait(held.is_file);row=lambda:[n for n in names(h) if n.startswith('Bỏ khỏi khay')]
        wait(lambda:len(row())==1);r.ask('press',h,row()[0]);wait(lambda:not row());assert file.is_file()
        post(h,0x100,27);closed();print('PASS it lies in the tray, and stays on the disk when the tray lets go',flush=True)
        before=u.GetClipboardSequenceNumber()
        h=begin();drag(h,(230,156),(870,516));finish(h,13)
        assert before==u.GetClipboardSequenceNumber() and len(list(captures.iterdir()))==1
        h=begin();drag(h,(100,120),(420,360));finish(h,83);assert len(list(captures.iterdir()))==2
        # Saved without the tray, its pictures are shown.
        h=portal('Keep');wait(lambda:sum('/' in n and ':' in n for n in names(h))>=2);post(h,0x100,27);closed()
        assert child.is_running();print('PASS saved, and shown among the pictures',flush=True)
    finally:r.close()

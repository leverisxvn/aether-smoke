"""The language, changed while everything runs. Part of replacement-test."""
import os,time
from pathlib import Path

def play(desk,bar,child,post,portal,wait,click,board,closed,cloud,file):
    from window_shot import stack
    folder=Path(os.environ['AETHER_RESULTS']);kept=lambda:file.read_text()
    def today(name):
        post(bar,0x802a,20);popup=portal('Today');time.sleep(1.1)
        stack([(desk,None),cloud(popup)],folder/name);post(popup,0x100,27);closed()
    def choose(x,word):
        post(bar,0x802a,27);popup=portal('Tray');time.sleep(1.1)
        click(popup,*board(popup,x,30));wait(lambda:kept()==word);time.sleep(.5)
        stack([(desk,None),cloud(popup)],folder/f'words-{word}.png')
        for _ in range(3):
            try:post(popup,0x100,27);time.sleep(.3)
            except AssertionError:break
        closed()
    assert kept()=='vi'
    # A panel that was open a moment ago is kept, in the language it had.
    today('today-vi.png');choose(329,'en');today('today-en.png')
    choose(286,'vi');assert child.is_running()
    print('PASS another language while everything runs, and back',flush=True)

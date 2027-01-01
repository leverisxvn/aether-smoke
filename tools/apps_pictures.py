"""The eight apps of Aether, drawn by themselves from sample data, and all of them on one
picture. No window is opened and nothing of this machine is on them.
   python tools/apps_pictures.py results/os1100"""
import subprocess,sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
sys.path.insert(0,'out/testlibs')
from PIL import Image
exe=Path('target/release/aether-app.exe').resolve();to=Path(sys.argv[1]);to.mkdir(parents=True,exist_ok=True)
# Name, app, size, and what stands in it.
ALL=[('files','files','1080x700','--weighed'),('tasks','tasks','1080x700',''),('notes','notes','760x700',''),('look','look','760x700',''),
     ('book','book','760x700',''),('play','play','760x700',''),('record','record','760x700','--kind=1'),('sum','sum','400x700','')]
# Pages of one of them, each for itself.
PAGES=[('tasks-services','tasks','980x720','--services'),('tasks-held','tasks','980x440','--holds')]
def one(a):
    name,app,size,more=a
    r=subprocess.run([exe,app,'--demo',f'--portrait={to/("app-"+name+".png")}',f'--size={size}',*more.split()],capture_output=True,text=True,timeout=60,creationflags=0x08000000)
    assert r.returncode==0,(name,r.stderr[-400:])
with ThreadPoolExecutor(3) as pool:list(pool.map(one,ALL+PAGES))
pic={n:Image.open(to/f'app-{n}.png').convert('RGB') for n,*_ in ALL}
gap=26;rows=[('files','notes','sum'),('tasks','look'),('book','play','record')];high=560
def fit(n):i=pic[n];return i.resize((round(i.width*high/i.height),high),Image.LANCZOS)
wide=max(sum(fit(n).width+gap for n in r)-gap for r in rows)
o=Image.new('RGB',(wide+2*gap,len(rows)*(high+gap)+gap),(26,26,26));y=gap
for r in rows:
    list_=[fit(n) for n in r];x=gap+(wide-sum(i.width+gap for i in list_)+gap)//2
    for i in list_:o.paste(i,(x,y));x+=i.width+gap
    y+=high+gap
o.save(to/'apps.png',optimize=True);print('PASS pictures of the apps',o.size)

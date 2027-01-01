"""Writes a new version number everywhere it stands.
   python -X utf8 tools/version.py 1.1.0 1.2.0"""
import hashlib,re,sys
from pathlib import Path
old,new=sys.argv[1:3]
def edit(path,*pairs):
    t=Path(path).read_text(encoding='utf8')
    for a,b in pairs:
        if b in t and a not in t:continue  # done before
        assert t.count(a)==1,(path,t.count(a),a);t=t.replace(a,b)
    Path(path).write_text(t,encoding='utf8',newline='')
edit('Cargo.toml',(f'version = "{old}"',f'version = "{new}"'))
edit('setup/setup.manifest',(f'version="{old}.0"',f'version="{new}.0"'))
edit('tools/aether-tabs/manifest.json',(f'"version":"{old}"',f'"version":"{new}"'))
p=Path('Cargo.lock');t=p.read_text(encoding='utf8')
p.write_text(t.replace(f'name = "aether-lab"\nversion = "{old}"',f'name = "aether-lab"\nversion = "{new}"'),encoding='utf8',newline='')
# The installer of the old version is what the new one is tried on.
exe=Path(f'dist/Aether-Smoke-{old}-Setup.exe');sha=hashlib.sha256(exe.read_bytes()).hexdigest()
p=Path('tools/setup_build.py');t=p.read_text(encoding='utf8')
t=re.sub(r"Aether-Smoke-[\d.]+-Setup\.exe'\n",f"Aether-Smoke-{old}-Setup.exe'\n",t,count=1)
t=re.sub(r"version=='[\d.]+' and baseline",f"version=='{new}' and baseline",t,count=1)
t=re.sub(r"hexdigest\(\)=='[0-9a-f]{64}'",f"hexdigest()=='{sha}'",t,count=1)
p.write_text(t,encoding='utf8',newline='')
p=Path('setup/Engine.cs');t=p.read_text(encoding='utf8')
if f'from=="{old}"' not in t:
    t,n=re.subn(r'(from=="[\d.]+")\) && from!=Version',rf'\1||from=="{old}") && from!=Version',t);assert n==1
    p.write_text(t,encoding='utf8',newline='')
# Results of a version lie in a folder of their own.
o,n=('os'+(v.split('.')[1] if v[0]=='0' else v.replace('.','')) for v in (old,new))
for p in [*Path('tools').glob('*.py'),*Path('tools').glob('*.sh')]:
    if p.name in('news.py','version.py'):continue
    t=p.read_text(encoding='utf8')
    if o in t:p.write_text(t.replace(o,n),encoding='utf8',newline='')
print('version',new)

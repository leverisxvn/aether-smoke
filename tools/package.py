"""Build native Core + optional Sessions. Prune verified generated outputs last."""
import argparse,hashlib,json,os,re,shutil,subprocess,tomllib
from pathlib import Path
from zipfile import ZipFile, ZIP_DEFLATED

project=Path(__file__).resolve().parents[1]
dist=project/'dist'
version=tomllib.loads((project/'Cargo.toml').read_text(encoding='utf8'))['package']['version']
products=['Aether Bar.exe','Aether Shell.exe','Aether App.exe']
def digest(data):
    return hashlib.sha256(data).hexdigest()

def check_path(path):
    if not path.is_absolute() or path.resolve()!=path or not path.is_relative_to(project):
        raise ValueError(path)

def prune(root,current):
    check_path(root)
    # Keep the matching recovery installer whenever a local installation still needs it.
    installed=Path(os.environ.get("LOCALAPPDATA",""))/"AetherSmoke/Core/install-v1.json"
    retained=set()
    for record in (installed,installed.with_name("upgrade-v1.json")):
        if record.exists():
            try:
                pinned=json.loads(record.read_text(encoding="utf8"))["Version"]
                if not isinstance(pinned,str) or not re.fullmatch(r"\d+\.\d+\.\d+",pinned):
                    raise ValueError(record)
                retained.add(pinned)
            except (OSError,ValueError,KeyError,TypeError):
                retained.add("*")
    for artifact in root.glob("Aether-Smoke-*-*.*"):
        m=re.fullmatch(r'Aether-Smoke-(\d+\.\d+\.\d+)-(Setup\.exe|Playbook\.apbx)',artifact.name)
        if not m or '*' in retained or m[1] in retained or tuple(map(int,m[1].split('.')))>=tuple(map(int,current.split('.'))):continue
        side=artifact.with_suffix(artifact.suffix+'.sha256')
        if not artifact.is_file() or not side.is_file() or artifact.is_symlink() or side.is_symlink():continue
        if side.read_text(encoding="utf8").strip()!=digest(artifact.read_bytes())+'  '+artifact.name:continue
        try:
            artifact.unlink()
            side.unlink()
        except PermissionError:pass
    for z in root.glob('Aether-Smoke-*-Windows-x64.zip'):
        match=re.fullmatch(r'Aether-Smoke-(\d+\.\d+\.\d+)(?:-(?:Core|Sessions))?-Windows-x64\.zip',z.name)
        if not match or tuple(map(int,match[1].split('.')))>=tuple(map(int,current.split('.'))):
            continue
        side=z.with_suffix('.zip.sha256')
        if not side.is_file() or z.is_symlink() or side.is_symlink():continue
        if side.read_text(encoding='utf8').strip()!=digest(z.read_bytes())+'  '+z.name:continue
        # Leave modified files, browser links, unrecognized files and active
        # binaries in place. Only drop exact copies from verified old ZIPs.
        old=root/match[1]
        with ZipFile(z) as archive:
            if archive.testzip() is not None:continue
            for flavor in ('Core','Sessions'):
                if f'-{flavor}-' not in z.name:continue
                folder=old/flavor
                check_path(folder)
                if (folder/'app.aether.sessions.json').exists():continue
                # Up to 1.5 there was a second way to start it.
                for name in products+['Aether Lite.cmd','aether-bridge.exe','Aether Desktop.cmd','Aether Quiet.cmd','Getting Started.md','Getting Started.en.md']:
                    item=folder/name
                    if item.is_file() and not item.is_symlink() and name in archive.namelist() and item.read_bytes()==archive.read(name):
                        try:item.unlink()
                        except PermissionError:pass
                for d in (folder,old):
                    if d.is_dir() and not any(d.iterdir()):d.rmdir()
        z.unlink()
        side.unlink()
        print('Retired',z.name)

def package(flavor):
    folder=dist/version/flavor
    check_path(folder)
    folder.mkdir(exist_ok=True,parents=True)
    flags=['--features','sessions'] if flavor=='Sessions' else []
    subprocess.run(['cargo','build','--release','--locked',*flags],check=True)
    names=products.copy()
    source=project/'target/release'
    for src,dst in [('aether-lab.exe',names[0]),('aether-shell.exe',names[1]),('aether-app.exe',names[2])]:
        shutil.copyfile(source/src,folder/dst)
    (folder/'Aether Desktop.cmd').write_bytes(b'@echo off\r\nstart "" "%~dp0Aether Shell.exe"\r\n')
    names.append('Aether Desktop.cmd')
    (folder/'Aether Quiet.cmd').write_bytes(b'@echo off\r\nstart "" "%~dp0Aether Shell.exe" --static-desktop\r\n')
    names.append('Aether Quiet.cmd')
    (folder/'Getting Started.md').write_text((project/'docs/40-condensate.md').read_text(encoding='utf8').split('## Kết quả')[0],encoding='utf8')
    names.append('Getting Started.md')
    shutil.copyfile(project/'docs/guide.en.md',folder/'Getting Started.en.md')
    names.append('Getting Started.en.md')
    # For the trial without Explorer.
    shutil.copyfile(project/'tools/login-check.ps1',folder/'login-check.ps1')
    names.append('login-check.ps1')
    if flavor=='Sessions':
        shutil.copyfile(source/'aether-bridge.exe',folder/'aether-bridge.exe')
        names.append('aether-bridge.exe')
        eco=folder/'Aether Sessions Eco'
        check_path(eco)
        eco.mkdir(exist_ok=True)
        for name in ('manifest.json','popup.js','sessions.js','tabs.html','tabs.js','wake.html','wake.js'):
            shutil.copyfile(project/'tools/aether-tabs'/name,eco/name)
            names.append('Aether Sessions Eco/'+name)
        # Same result as tools/Session-Mode.ps1 Eco, without the need for PowerShell 7.
        manifest=json.loads((eco/'manifest.json').read_text(encoding='utf8'))
        for key in ('background','version_name'):manifest.pop(key,None)
        manifest['version_name']=manifest['version']+' Eco'
        (eco/'manifest.json').write_text(json.dumps(manifest,indent=2,ensure_ascii=False)+'\n',encoding='utf8')
        manifest=json.loads((eco/'manifest.json').read_text(encoding='utf8'))
        if 'background' in manifest or manifest['version']!=version:raise ValueError('Eco manifest')
        names.append('Register-Browser.ps1')
        script=(project/'tools/Register-Browser.ps1').read_text(encoding='utf8').replace('$ReleaseDir="dist"','$ReleaseDir="."').replace('$PSScriptRoot\\..\\$ReleaseDir','$PSScriptRoot\\$ReleaseDir')
        (folder/names[-1]).write_text(script,encoding='utf8')
    else:
        binary=(folder/names[0]).read_bytes()
        if b'wake.html#' in binary or b'pbfnfeoencmodlmlmddolegmgaidmdjp' in binary:
            raise ValueError('Core contains browser activation code')
    final=dist/f'Aether-Smoke-{version}-{flavor}-Windows-x64.zip'
    tmp=final.with_suffix('.zip.partial')
    check_path(tmp)
    with ZipFile(tmp,'w',compression=ZIP_DEFLATED,compresslevel=8) as z:
        for name in names:z.write(folder/name,name)
    with ZipFile(tmp) as z:
        if z.testzip() or set(z.namelist())!=set(names):raise ValueError(final)
        for name in names:
            if z.read(name)!=(folder/name).read_bytes():raise ValueError(name)
    tmp.replace(final)
    final.with_suffix('.zip.sha256').write_text(digest(final.read_bytes())+'  '+final.name+'\n',newline='\n')
    print(final.name,final.stat().st_size,'bytes')

if __name__=='__main__':
    os.chdir(project)
    parser=argparse.ArgumentParser()
    parser.add_argument('--versioned',action='store_true',help='Compatibility flag, releases are always versioned')
    parser.add_argument('--keep-cache',action='store_true')
    parser.add_argument('--keep-old',action='store_true',help='Leave earlier releases in dist')
    args=parser.parse_args()
    if not re.fullmatch(r'\d+\.\d+\.\d+',version):raise ValueError(version)
    for flavor in ('Sessions','Core'):package(flavor)
    for flavor in ('Sessions','Core'):
        z=dist/f'Aether-Smoke-{version}-{flavor}-Windows-x64.zip'
        if z.with_suffix('.zip.sha256').read_text(encoding='utf8').split()[0]!=digest(z.read_bytes()):
            raise ValueError(z)
    # Keep unversioned launchers used by existing local test scripts current.
    for name in products:
        target=dist/name
        check_path(target)
        shutil.copyfile(dist/version/'Core'/name,target)
    from setup_build import build
    build(project,version,dist/version/'Core')
    if not args.keep_old:prune(dist,version)
    if not args.keep_cache:
        check_path(project/'target')
        subprocess.run(['cargo','clean','--target-dir',str(project/'target')],check=True)

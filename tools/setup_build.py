"""Build the same reviewed installer for direct launch and AME Wizard."""
import yaml, zlib
import os, re, tempfile, subprocess, hashlib, shutil, xml.etree.ElementTree as ET
from pathlib import Path
def words(src):
    """Every sentence of the installer has its English."""
    read=lambda f:(src/f).read_text(encoding='utf8')
    table=set(re.findall(r'\{"((?:[^"\\]|\\.)*)","',read('Words.cs')))
    texts=[x for f in ('Engine.cs','Wizard.cs') for x in re.findall(r'"((?:[^"\\]|\\.)*)"',read(f))]
    page=read('Wizard.xaml');texts+=re.findall(r'"([^"]*)"',page)+re.findall(r'>([^<>]+)<',page)
    parts={q for x in texts for l in x.split('\\r\\n') for q in re.split(r' {3,}(?:[·→] {3,})?',l)}
    lost={q for q in parts if re.search('[ạ-ỹàáâãèéêìíòóôõùúýăđĩũơưĐ]',q)}-table
    assert table and not lost,('no English for',lost)
def build(root, version, core):
    src=root/'setup'
    words(src)
    shots=root/'results/os1100'
    out=root/'dist'
    shots.mkdir(parents=True,exist_ok=True)
    # Offscreen outputs illustrate the options. The live renderer never loads them.
    from PIL import Image
    native=subprocess.check_output([core/'Aether Bar.exe','--stream-bar','--desktop-preview','--desktop-native-preview','--rest'],timeout=30)
    assert len(native)==1920*1200*4
    Image.frombytes('RGB',(1920,1200),native,'raw','BGRX').save(shots/'native.png')
    (root/'out').mkdir(exist_ok=True)
    fw=Path(os.environ['SystemRoot'])/'Microsoft.NET/Framework64/v4.0.30319'
    seven=shutil.which('7z') or str(Path(os.environ['ProgramFiles'])/'7-Zip/7z.exe')
    with tempfile.TemporaryDirectory(dir=root/'out') as tmp:
        d=Path(tmp)
        pb=d/'Playbook'
        (pb/'Executables').mkdir(parents=True)
        (pb/'Configuration').mkdir()
        xml=(src/'playbook.conf').read_text(encoding='utf8').replace('@VERSION@',version)
        assert ET.fromstring(xml).findtext('Version')==version
        (pb/'playbook.conf').write_text(xml,encoding="utf-8")
        shutil.copyfile(src/'Configuration/main.yml',pb/'Configuration/main.yml')
        page=ET.fromstring(xml).find("FeaturePages/RadioPage")
        modes=[e.text for e in page.findall("Options/RadioOption/Name")]
        assert modes==["adaptive","eco","still"] and page.attrib["DefaultOption"] in modes
        task=(pb/'Configuration/main.yml').read_text(encoding='utf8')
        assert task.count("!run:")==len(modes)
        class Reader(yaml.SafeLoader):
            pass
        Reader.add_constructor("!run:",lambda loader,node: {"run":loader.construct_mapping(node,deep=True)})
        steps=yaml.load(task,Loader=Reader)["actions"]
        assert len(steps)==len(modes)
        for mode,action in zip(modes,steps):
            a=action["run"]
            assert a["runas"]=="currentUser" and a["option"]==mode and a["args"]=="--"+mode
            assert a["wait"] and a["exeDir"] and a["exe"]=="AetherSetup.exe"
        exe=pb/'Executables/AetherSetup.exe'
        (d/'version.cs').write_text('[assembly:System.Reflection.AssemblyVersion("'+version+'.0")]')
        refs=[fw/'WPF'/x for x in ['PresentationCore.dll','PresentationFramework.dll','WindowsBase.dll']]
        refs.extend(fw/x for x in ['System.Xaml.dll','System.Web.Extensions.dll','Microsoft.CSharp.dll'])
        resources={'wizard':src/'Wizard.xaml'}
        for name in ('Bar','Shell','App'):
            raw=(core/f'Aether {name}.exe').read_bytes();z=zlib.compressobj(9,zlib.DEFLATED,-15)
            (d/name).write_bytes(z.compress(raw)+z.flush());resources[name.lower()]=d/name
        for n,name in enumerate(('Mist','Calm','Ember')):
            raw=subprocess.check_output([core/'Aether Bar.exe','--stream-bar','--desktop-preview','--desktop-native-preview','--rest','--dock-only',f'--preset={n}'],timeout=30)
            # Only the smoke: the strip at the bottom is cut away.
            Image.frombytes('RGB',(1920,1200),raw,'raw','BGRX').crop((60,0,1860,1124)).resize((1350,843),Image.LANCZOS).save(d/f'{name}.jpg',quality=90)
            resources[name]=d/f'{name}.jpg'
        from program_icon import save
        save(core/'Aether Bar.exe',d/'aether.ico')
        subprocess.run([str(fw/'csc.exe'),'/nologo','/codepage:65001','/target:winexe','/platform:x64',
            '/optimize+','/warnaserror+','/win32icon:'+str(d/'aether.ico'),'/win32manifest:'+str(src/'setup.manifest'),'/out:'+str(exe),*['/r:'+str(r) for r in refs],
            *['/resource:'+str(p)+','+k for k,p in resources.items()],
            str(src/'Engine.cs'),str(src/'Words.cs'),str(src/'Wizard.cs'),str(d/'version.cs')],check=True)
        result=subprocess.run([exe,'--self-test'],cwd=shots,timeout=40)
        if result.returncode:raise RuntimeError((shots/'setup-test.txt').read_text(encoding="utf8"))
        away=d/'Away.exe';shutil.copyfile(exe,away)
        assert subprocess.run([away,'--self-test-away'],timeout=20).returncode==0 and not away.exists()
        for screen in ('setup.png','options.png','setup-en.png','options-en.png','remove-en.png'):
            with Image.open(shots/screen) as picture:
                assert picture.getbbox() and picture.getextrema()[0][1]>150
        baseline=out/'Aether-Smoke-1.9.0-Setup.exe'
        if version=='1.10.0' and baseline.is_file() and hashlib.sha256(baseline.read_bytes()).hexdigest()=='c40217ff42f80b3998b22f2a01e499a7800792414c9dbcdca4e70682c5324d75':
            runner=d/'UpgradeTest.exe'
            subprocess.run([str(fw/'csc.exe'),'/nologo','/codepage:65001','/target:exe','/platform:x64','/warnaserror+',
                '/out:'+str(runner),str(root/'tools/setup-upgrade-test.cs')],check=True)
            result=subprocess.run([runner,baseline,exe,d/'fixture',shots/'upgrade.png'],cwd=d,timeout=35,stdout=subprocess.PIPE,check=True)
            (shots/'upgrade-test.txt').write_bytes(result.stdout)
        archive=d/'Aether.apbx' 
        def run(*args,work=pb):
            subprocess.run([seven,*args],check=True,cwd=work,stdout=subprocess.DEVNULL)
        run('a','-t7z','-pmalte','-mx=7',str(archive),'Configuration','playbook.conf','Executables')
        run('t','-pmalte',str(archive))
        check=d/'extracted'
        run('x','-pmalte',str(archive),'-o'+str(check))
        assert {p.relative_to(check).as_posix() for p in check.rglob('*') if p.is_file()}=={'playbook.conf','Configuration/main.yml','Executables/AetherSetup.exe'}
        for f in pb.rglob('*'):
            if f.is_file():assert f.read_bytes()==(check/f.relative_to(pb)).read_bytes()
        for path,kind in [(exe,'Setup.exe'),(archive,'Playbook.apbx')]:
            dest=out/f'Aether-Smoke-{version}-{kind}'
            shutil.copyfile(path,dest)
            token=hashlib.sha256(dest.read_bytes()).hexdigest()
            dest.with_suffix(dest.suffix+'.sha256').write_text(token+'  '+dest.name+'\n',newline='\n')
            print('Verified',dest.name,dest.stat().st_size)
if __name__=='__main__':
    from package import project,version
    build(project,version,project/'out/shell')

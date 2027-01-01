"""Exercise retention with disposable, local archives."""
from package import ZipFile,prune,digest,project
from tempfile import TemporaryDirectory
from pathlib import Path
with TemporaryDirectory(dir=project/'out') as tmp:
    root=Path(tmp).resolve()
    def fixture(version,kind='Core'):
        folder=root/version/kind
        folder.mkdir(parents=True)
        z=root/f'Aether-Smoke-{version}-{kind}-Windows-x64.zip'
        with ZipFile(z,'w') as f:
            for name in ('Aether Bar.exe','Aether Shell.exe','Aether App.exe'):
                (folder/name).write_bytes(b'fixture')
                f.writestr(name,b'fixture')
        z.with_suffix('.zip.sha256').write_text(digest(z.read_bytes())+'  '+z.name)
        return z,folder
    old,folder=fixture('0.1.0')
    (folder/'Aether Shell.exe').write_bytes(b'local edit')
    linked,profile=fixture('0.2.0','Sessions')
    (profile/'app.aether.sessions.json').write_text('{}')
    current,_=fixture('0.3.0')
    future,_=fixture('0.4.0')
    changed,_=fixture('0.0.1')
    changed.write_bytes(b'modified')
    setup=root/'Aether-Smoke-0.2.0-Setup.exe'
    setup.write_bytes(b'test setup')
    setup.with_suffix('.exe.sha256').write_text(digest(setup.read_bytes())+'  '+setup.name)
    import os
    os.environ['LOCALAPPDATA']=str(root)
    journal=root/'AetherSmoke/Core/install-v1.json'
    journal.parent.mkdir(parents=True)
    journal.write_text('{"Version":"0.2.0"}')
    prune(root,'0.3.0')
    assert setup.exists()
    journal.unlink()
    pending=journal.with_name("upgrade-v1.json")
    pending.write_text('{"Version":"0.2.0"}')
    prune(root,'0.3.0')
    assert setup.exists()
    pending.write_text('{')
    prune(root,'0.3.0')
    assert setup.exists()
    pending.unlink()
    prune(root,'0.3.0')
    assert all(p.exists() for p in (current,future,changed))
    assert not setup.exists()
    assert not old.exists() and not (folder/'Aether Bar.exe').exists() and not (folder/'Aether App.exe').exists()
    assert (folder/'Aether Shell.exe').read_bytes()==b'local edit'
    assert (profile/'Aether Bar.exe').is_file()
    print('PASS protects linked, modified, current and future files')

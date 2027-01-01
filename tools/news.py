"""Takes the documents from one version to the next.
   python -X utf8 tools/news.py 0.35.0 0.36.0 folder
The folder holds news.md, results.md (the section with what was checked) and readme.md."""
import re,sys
from pathlib import Path
old,new,work=sys.argv[1],sys.argv[2],Path(sys.argv[3])
# 0.38.0 has its results in os38, 1.0.0 in os100.
folder=lambda v:'os'+(v.split('.')[1] if v[0]=='0' else v.replace('.',''))
a,b=old[:-2],new[:-2];oa,ob=folder(old),folder(new)
read=lambda p:Path(p).read_text(encoding='utf8')
def edit(path,*pairs):
    t=read(path);work.joinpath(Path(path).name+'.before').write_text(t,encoding='utf8')
    for x,y in pairs:
        assert x in t,(path,x);t=t.replace(x,y)
    return t
# The version before the old one: the page compares these two, whatever their numbers are.
last=re.search(r'## Nâng cấp từ 0\.28\.0 đến (\d+\.\d+)\.0',read('docs/40-condensate.md'))[1]
ol=folder(last+'.0')
# A heading may have a name of its own behind the number.
head=re.search(rf'^## Mới trong {re.escape(a)}\b.*\n',read('docs/40-condensate.md'),re.M)[0]
t=edit('docs/40-condensate.md',(f'# Aether Smoke {a} ·',f'# Aether Smoke {b} ·'),(head,read(work/'news.md').strip()+'\n\n'+head),(f'Aether-Smoke-{old}-',f'Aether-Smoke-{new}-'),(f'## Nâng cấp từ 0.28.0 đến {last}.0',f'## Nâng cấp từ 0.28.0 đến {old}'))
i,j=t.index('## Kết quả kiểm thử'),t.index('### Tái lập')
Path('docs/40-condensate.md').write_text(t[:i]+read(work/'results.md').strip()+'\n\n'+t[j:],encoding='utf8')
t=edit('README.md',(f'Smoke Shell · {old} cho',f'Smoke Shell · {new} cho'),(f'**Mới trong {a}:**',read(work/'readme.md').strip()+f'\n\n**Mới trong {a}:**'),(f'download/v{old}/',f'download/v{new}/'),(f'Aether-Smoke-{old}-',f'Aether-Smoke-{new}-'),(f'từ 0.28.0 đến {last}.0',f'từ 0.28.0 đến {old}'),(f'số đo {a}]',f'số đo {b}]'),(f'[tài liệu {a}]',f'[tài liệu {b}]'))
Path('README.md').write_text(t.replace(f'results/{oa}/scene-',f'results/{ob}/scene-'),encoding='utf8')
t=edit('docs/condensate.html',(f'{oa}/','@/'))
# The style has numbers of its own, 1.6 for a line is no version.
style,t=t.split('</style>')
t=t.replace(f'{ol}/',f'{oa}/').replace('@/',f'{ob}/').replace(a,'@').replace(last,a).replace('@',b).replace(f'{oa}/layers.png','os33/layers.png')
Path('docs/condensate.html').write_text(style+'</style>'+t,encoding='utf8')
t=edit('docs/43-dang-nhap.md',(f'Aether-Smoke-{old}-',f'Aether-Smoke-{new}-'))
Path('docs/43-dang-nhap.md').write_text(t,encoding='utf8')

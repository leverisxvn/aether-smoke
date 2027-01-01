from pathlib import Path
import csv,statistics
root=Path('results/events')
print('| Trình duyệt | Khôi phục cao nhất | Thao tác | Nghỉ | Nghỉ cao nhất | USS khi nghỉ |')
print('|---|---:|---:|---:|---:|---:|')
for app in ['chrome','edge']:
 rows=list(csv.DictReader((root/(app+'.csv')).open()))
 cold=list(csv.DictReader((root/(app+'-restore.csv')).open()))
 assert any(float(x['bridge'])>0 for x in cold)
 def value(phase,key='total_ws',fn=statistics.median):
  data=[float(x[key]) for x in rows if x['phase']==phase]
  assert len(data)==(12 if phase=='active' else 16)
  return fn(data)
 vals=[max(float(x['total_ws']) for x in cold),value('active'),value('sleep'),value('sleep',fn=max),value('sleep','total_uss')]
 print('| '+app.title()+' | '+' | '.join(f'{v:.2f}'.replace('.',',') for v in vals)+' |')

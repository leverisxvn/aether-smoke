"""Summarize matched RAM samples in MiB. No peak summation."""
from pathlib import Path
import csv,statistics
root=Path("results/cold")
print("|Trình duyệt|Giai đoạn|Bar WS|Bridge WS|Renderer WS|Tổng WS|WS cao nhất|Tổng USS|USS cao nhất|")
print("|---|---|---:|---:|---:|---:|---:|---:|---:|")
for engine in ("chrome","edge"):
 rows=list(csv.DictReader((root/(engine+".csv")).open()))
 for phase,title in [("idle","Nghỉ"),("active","Thao tác"),("settled","Sau thao tác")]:
  data=[r for r in rows if r["phase"]==phase]
  assert len(data)==24
  for r in data:
   for suffix in ["ws","uss"]:
    assert abs(sum(float(r[k+"_"+suffix]) for k in ["bar","renderer","bridge"])-float(r["total_"+suffix]))<0.001
  def val(key,fn=statistics.median):
   return f"{fn(float(r[key]) for r in data):.2f}".replace(".",",")
  print("|"+"|".join([engine.title(),title,*[val(k) for k in ["bar_ws","bridge_ws","renderer_ws","total_ws"]],val("total_ws",max),val("total_uss"),val("total_uss",max)])+"|")

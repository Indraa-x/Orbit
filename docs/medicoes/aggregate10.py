from pathlib import Path
import csv,statistics as st
def rows(path,filename):
 with open(Path(path)/filename)as f:return [[float(v)for v in r]for r in list(csv.reader(f))[1:]]
def pct(v,p=.95):return sorted(v)[int(len(v)*p)]
def fmt(v):return ('%.2f'%v).replace('.',',')
windows=[('Logo',0,.88),('Abas rápidas',1.14,4.04),('Rolagem',4.05,6.23),('Categorias',6.60,8.44),('Energia',8.90,11.07),('Downloads',11.5,14.09),('Barra inferior',14.1,16.06)]
def measure(d):
 data=rows(d,'picker.csv')
 results={}
 for label,a,b in windows:
  if label=='Logo' and (Path(d)/'screen.txt').read_text().startswith('1920'):continue
  samples=[r for r in data if a<=r[0]<b]
  elapsed=[(r[1]-r[0])*1000 for r in samples]
  gaps=[(y[1]-x[1])*1000 for x,y in zip(samples,samples[1:])]
  results[label]=(len(elapsed),pct(elapsed),pct(gaps),max(gaps),sum(t>20 for t in gaps))
 return results
def report(groups):
 lines=[]
 totals=[0,0];counts=[0,0]
 for suffix in groups:
  dirs=['pair'+v+suffix for v in ['9','10']]
  size=(Path(dirs[0])/'screen.txt').read_text().strip()
  assert (Path(dirs[1])/'screen.txt').read_text().strip()==size
  base,new=[measure(d)for d in dirs]
  cx,cy=[fmt(st.mean(q[1] for q in rows(d,'cpu.csv')))for d in dirs]
  lines.extend([f'### {size.split()[0]} × {size.split()[1]}','',f'CPU média do sistema de {cx}% na Alpha 9 e {cy}% na Alpha 10.','',
    '| Trecho | Quadros | Desenho p95 | Intervalo p95 | Pior intervalo | Acima de 20 ms |',
    '| --- | ---: | ---: | ---: | ---: | ---: |'])
  for label in base:
   l,r=base[label],new[label]
   vals=[' → '.join(str(x)if i in (0,4) else fmt(x)for x in [l[i],r[i]]) for i in range(5)]
   lines.append('| '+label+' | '+' | '.join(vals)+' |')
   for i,v in enumerate([l,r]):totals[i]+=v[4];counts[i]+=v[0]-1
  lines.append('')
 return '\n'.join(lines),totals,counts
if __name__=='__main__':
 import sys
 if hasattr(sys.stdout,'reconfigure'):sys.stdout.reconfigure(encoding='utf-8')
 table,totals,counts=report(sys.argv[1])
 print(table)
 print('Intervalos acima de 20 ms',totals,'Total de intervalos',counts)

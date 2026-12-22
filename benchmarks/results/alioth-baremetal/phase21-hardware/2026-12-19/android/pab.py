# Paired A/B on the phone. usage: pab.py MODEL WORKERS REPS LABEL=BIN[:extra flags] LABEL=BIN[...]
import subprocess,re,sys,statistics as st,os
ADB=os.path.expanduser('~/Library/Android/sdk/platform-tools/adb')
P='The history of computing is long and full of surprises. '*12
M,W,N=sys.argv[1],sys.argv[2],int(sys.argv[3])
V=[a.split('=',1) for a in sys.argv[4:]]
def sh(c): return subprocess.run([ADB,'-s',os.environ['ANDROID_SERIAL'],'shell',c],capture_output=True,text=True).stdout
def temp(): return int(re.search(r'temperature: (\d+)',sh('dumpsys battery')).group(1))/10
def run(spec):
    b,_,x=spec.partition(':')
    mask={'1':'40','2':'30','4':'f0'}[W]
    o=sh(f'cd /data/local/tmp/p21 && taskset {mask} ./{b} run --model models/{M}.gguf --prompt "{P.strip()}" -n 33 --workers {W} --print-token-ids {x} 2>&1')
    f=lambda k:float(re.search(k+r': ([\d.]+) tok/s',o).group(1))
    return f('prefill'),f('decode'),re.search(r'^\[.*\]$',o,re.M).group(0)
t0=temp(); R={l:[] for l,_ in V}
for i in range(N):
    for l,s in (V if i%2==0 else V[::-1]): R[l].append(run(s))
ids={r[2] for v in R.values() for r in v}
print(M,'workers',W,'batt C',t0,'->',temp(),'tokens identical' if len(ids)==1 else 'TOKENS DIFFER')
a=R[V[0][0]]
for l,_ in V:
    r=R[l]
    print(f'  {l:10}',*(f"{n} {st.median(x[k] for x in r):.1f} [{min(x[k] for x in r):.1f}-{max(x[k] for x in r):.1f}] paired x{st.median(y[k]/x[k] for x,y in zip(a,r)):.3f}" for k,n in ((0,'prefill'),(1,'decode'))))

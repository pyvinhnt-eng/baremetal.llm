import json,re,sys,glob,os
D=os.path.dirname(os.path.abspath(__file__))
med=lambda x:sorted(x)[len(x)//2] if len(x)%2 else sum(sorted(x)[len(x)//2-1:len(x)//2+1])/2
rows={}
for f in sorted(glob.glob(D+'/[AB]f-*-r*.log')):
    n=os.path.basename(f)[:-4]; t=open(f,'rb').read().decode('utf8','replace')
    m=re.search(r'^(\{"schema_version.*\})\s*$',t,re.M)
    if not m: print(n,'NO RECORD'); continue
    try: r=json.loads(m[1])
    except Exception as e: print(n,'BAD JSON',e); continue
    runs=r['runs']; P=len(r['config']['prompt_tokens'])
    pre=med([P*1e9/x['prefill_ns'] for x in runs if x.get('prefill_ns')]) if runs else None
    lat=[l for x in runs for l in x['token_latencies_ns']]; dec=1e9/med(lat) if lat else None
    pk=re.search(r'cpufreq summary peak=(\d+) C throttle_steps=(\d+)',t); g=[x['generated'] for x in runs]
    print(n,r['git_commit'][:7],'layout',r['provenance']['weight_layout'].get('value'),'prefill %s decode %s'%tuple('%.1f'%v if v else '-' for v in(pre,dec)),'peak/steps',pk and pk.groups(),'fail',r.get('failure'))
    v,mo,k=re.match(r'([AB])f-(\w+)-r(\d+)',n).groups(); rows[v,mo,k]=(pre,dec,g[0] if g else None,all(x==g[0] for x in g))
for mo in('q4','q8','km'):
    ks=[k for v,m,k in rows if v=='A' and m==mo and ('B',mo,k) in rows]
    ok=[k for k in ks if rows['A',mo,k][0] and rows['B',mo,k][0]]
    if ok:
        for i,nm in((0,'prefill'),(1,'decode')):
            q=[rows['B',mo,k][i]/rows['A',mo,k][i] for k in ok]; print(mo,nm,'new/old %.3f (%.3f-%.3f) pairs %d'%(med(q),min(q),max(q),len(q)))
        print(mo,'tokens equal',all(rows['A',mo,k][2]==rows['B',mo,k][2] and rows['A',mo,k][3] and rows['B',mo,k][3] for k in ok))

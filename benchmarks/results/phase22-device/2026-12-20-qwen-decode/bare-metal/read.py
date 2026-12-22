import json,re,sys,glob,os
D=os.path.dirname(os.path.abspath(__file__))
med=lambda x:sorted(x)[len(x)//2] if len(x)%2 else sum(sorted(x)[len(x)//2-1:len(x)//2+1])/2
rows={}
for f in sorted(glob.glob(D+'/*-km-r*.log')):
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
    v,k=re.match(r'(old|new|oldr|newr)-km-r(\d+)',n).groups(); rows[v,k]=(pre,dec,g[0] if g else None,all(x==g[0] for x in g))
for a,b in (('old','new'),('oldr','newr')):
    ks=[k for v,k in rows if v==a and (b,k) in rows and rows[a,k][0] and rows[b,k][0]]
    for i,nm in((0,'prefill'),(1,'decode')):
        q=[rows[b,k][i]/rows[a,k][i] for k in ks]
        if q: print(b+'/'+a,nm,'%.3f (%.3f-%.3f) pairs %d'%(med(q),min(q),max(q),len(q)))
    if ks: print('tokens equal',all(rows[a,k][2]==rows[b,k][2] and rows[a,k][3] and rows[b,k][3] for k in ks))


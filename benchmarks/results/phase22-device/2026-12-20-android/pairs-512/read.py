import json,glob,os,statistics as st
d=os.path.dirname(os.path.abspath(__file__))
def rd(m,v,p):
    r=json.load(open(f'{d}/{m}-{v}-{p}.json')); runs=r['runs']
    lat=[x for q in runs for x in q['token_latencies_ns']]
    return 512e9/st.median(q['prefill_ns'] for q in runs),1e9/st.median(lat),[q['generated'] for q in runs],r['git_commit'][:7],r.get('weight_layout',r.get('quantization'))
for m in ('smollm2-135m-q4_0','smollm2-135m-q8_0','qwen3.5-0.8b-q4_k_m'):
    P=[];D=[];eq=[]
    for p in range(1,6):
        o,n=rd(m,'old',p),rd(m,'new',p); P.append(n[0]/o[0]);D.append(n[1]/o[1]);eq.append(o[2]==n[2] and len(o[2][0])>0)
        print(m,p,o[3],n[3],o[4],n[4],'prefill %.1f %.1f decode %.1f %.1f'%(o[0],n[0],o[1],n[1]))
    for k,x in(('prefill',P),('decode',D)): print(f'  {k} new/old median {st.median(x):.3f} range {min(x):.3f}-{max(x):.3f}')
    print('  tokens equal',all(eq))

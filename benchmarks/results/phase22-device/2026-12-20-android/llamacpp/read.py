import json,os,statistics as st
d=os.path.dirname(os.path.abspath(__file__))
for m in ('smollm2-135m-q4_0','smollm2-135m-q8_0','qwen3.5-0.8b-q4_k_m'):
    P=[];D=[];o=[];l=[];od=[];ld=[];eq=[]
    for p in range(1,5):
        a=json.load(open(f'{d}/{m}-ours-{p}.json'))['runs'][0]; b=json.load(open(f'{d}/{m}-llama-{p}.json'))
        pa,pb=512e9/a['prefill_ns'],512e9/b['prefill_ns']; da,db=(1e9/st.median(x['token_latencies_ns']) for x in (a,b))
        P.append(pa/pb);D.append(da/db);o.append(pa);l.append(pb);od.append(da);ld.append(db)
        n=0
        for x,y in zip(a['generated'],b['generated']):
            if x!=y: break
            n+=1
        eq.append(n)
    f=lambda x:'%.3f (%.3f-%.3f)'%(st.median(x),min(x),max(x))
    print(m,'prefill ours %.1f llama.cpp %.1f ratio %s | decode ours %.1f llama.cpp %.1f ratio %s | equal leading tokens of 64: %s'%(st.median(o),st.median(l),f(P),st.median(od),st.median(ld),f(D),eq))

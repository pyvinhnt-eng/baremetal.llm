import re,glob,statistics as st
R={};tok=set();pt=set()
for f in sorted(glob.glob("*.txt"),key=lambda f:int(f.split("-")[0])):
    s=open(f,errors="replace").read().replace("\r","")
    n,c=f[:-4].split("-")
    m=re.search(r"TIMINGS.*?prefill_tok_s=([\d.]+) decode_tok_s=([\d.]+)",s)
    t=re.search(r"BMLLM: (?:INFER )?TOKENS ([\d,]+)",s); p=re.search(r"PROMPT_TOKENS ([\d,]+)",s)
    l=re.search(r"MODEL_LOAD .*? ms=(\d+)",s)
    tr=re.findall(r"THERMAL TRACE ms=(\d+) temp=(\d+) .*?tok=(\d+) row=(\S+) MHz=(\S+)",s)
    dec=[x for x in tr if int(x[2])>1]; pre=[x for x in tr if int(x[2])<=1]
    g=lambda a:[int(x[4].split("/")[1]) for x in a]
    print(n,c,m and m.groups(),"load",l and l[1],"tokens",t and hash(t[1])%9999,t and t[1].count(",")+1,"| gold MHz prefill",g(pre) and round(st.mean(g(pre))),"decode",g(dec) and round(st.mean(g(dec))),"| peak",max([int(x[1]) for x in tr] or [0]),"PASS" if "INFER PASS" in s else "FAIL")
    R.setdefault(c,[]).append(tuple(map(float,m.groups())))
    tok.add(t and t[1])
for c,v in R.items(): print(c,*[f"{st.median(x):.2f} ({min(x)}-{max(x)})" for x in zip(*v)])
print("distinct outputs",len(tok))

import struct,sys,hashlib
d=open(sys.argv[1],'rb').read(); h=d[4096:]; hs=struct.unpack_from('<I',h,8)[0]; ts=struct.unpack_from('<I',h,44)[0]; t=h[hs:hs+ts]
hh=bytearray(h[:hs]); ck=bytes(hh[12:44]); hh[12:44]=b'\0'*32
assert hashlib.sha256(hh).digest()==ck and hashlib.sha256(t).digest()==h[48:80]
po,pn,ps=struct.unpack_from('<III',h,80); eo,en,es=struct.unpack_from('<III',h,92); bo,bn,bsz=struct.unpack_from('<III',h,116)
assert bn==1 and t[bo+24:bo+32]==b'userdata'; size=struct.unpack_from('<Q',t,bo+16)[0]//512
allx=[]
for i in range(pn):
    p=t[po+i*ps:po+(i+1)*ps]; name=p[:36].split(b'\0')[0].decode(); fe,ne=struct.unpack_from('<II',p,40); start=0; lines=[]
    for k in range(ne):
        n,ty,td,src=struct.unpack_from('<QIQI',t,eo+(fe+k)*es); assert ty==0 and src==0 and n%8==0 and td%8==0 and td>0 and td+n<=size
        allx.append((td,n,name)); lines.append(f"linear {start} {n} /dev/block/by-name/userdata {td}"); start+=n
    print(name,'extents',ne,'bytes',start*512)
    if name=='system_gsi':
        assert start*512==734003200; open(sys.argv[2],'w').write(' '.join(lines)); print([x[:2] for x in allx])
allx.sort(); assert all(a[0]+a[1]<=b[0] for a,b in zip(allx,allx[1:])); print('in range, aligned, no overlap; bdev sectors',size)

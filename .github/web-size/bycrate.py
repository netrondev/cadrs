import sys,mmap,re,collections
d=open(sys.argv[1],'rb').read()
def leb(i):
    r=s=0
    while True:
        b=d[i];i+=1;r|=(b&127)<<s;s+=7
        if b<128:return r,i
i=8;secs={}
while i<len(d):
    id=d[i];n,j=leb(i+1)
    key=id
    if id==0:
        l,k=leb(j);key=d[k:k+l].decode()
    secs[key]=(j,n);i=j+n
# imports: count funcs
j,n=secs[2];c,k=leb(j);nimp=0
for _ in range(c):
    for _ in range(2):
        l,k=leb(k);k+=l
    kind=d[k];k+=1
    if kind==0: _,k=leb(k);nimp+=1
    elif kind==1:
        k+=1;fl=d[k];k+=1;_,k=leb(k)
        if fl&1:_,k=leb(k)
    elif kind==2:
        fl=d[k];k+=1;_,k=leb(k)
        if fl&1:_,k=leb(k)
    elif kind==3: k+=2
j,n=secs[10];c,k=leb(j);sizes=[]
for _ in range(c):
    s,k=leb(k);sizes.append(s);k+=s
j,n=secs['name'];l,k=leb(j);k+=l;end=j+n;names={}
while k<end:
    sid=d[k];sn,k=leb(k+1)
    if sid==1:
        c,p=leb(k)
        for _ in range(c):
            idx,p=leb(p);l,p=leb(p);names[idx]=d[p:p+l].decode('utf8','replace');p+=l
    k+=sn

import pickle
CR=re.compile(r'Cs[0-9A-Za-z]+_(\d+)')
def crates(nm):
    out=[]
    for m in CR.finditer(nm):
        n=int(m.group(1));out.append(nm[m.end():m.end()+n].lstrip('_'))
    return out
STD={'core','alloc','std','hashbrown','serde','serde_core'}
first=collections.Counter();spec=collections.Counter();fam=collections.Counter()
def family(c):
    for p in ('cadmpeg','bevy','wgpu','naga','cadrs_kernel','cadrs_app','cadrs_eda','cadrs_core','cadrs_ui','cadrs','iroh','winit'):
        if c.startswith(p):return p+'*'
    return c
tot=0
for fi,sz in enumerate(sizes):
    cs=crates(names.get(fi+nimp,'?')) or ['?']
    tot+=sz;first[cs[0]]+=sz
    ns=[c for c in cs if c not in STD] or cs
    spec[ns[-1]]+=sz;fam[family(ns[-1])]+=sz
print('functions',len(sizes),'code MB',round(tot/1e6,1))
print('--- by family of the last non-std crate named (who instantiated it, roughly)')
for c,s_ in fam.most_common(30):print(f'{s_/1e6:8.1f} MB  {c}')
print('--- by that crate')
for c,s_ in spec.most_common(45):print(f'{s_/1e6:8.1f} MB  {c}')
print('--- by defining (first) crate')
for c,s_ in first.most_common(25):print(f'{s_/1e6:8.1f} MB  {c}')

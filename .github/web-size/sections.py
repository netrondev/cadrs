import sys,mmap
f=open(sys.argv[1],'rb');d=mmap.mmap(f.fileno(),0,access=mmap.ACCESS_READ)
def leb(i):
    r=s=0
    while True:
        b=d[i];i+=1;r|=(b&127)<<s;s+=7
        if b<128:return r,i
i=8
names={0:'custom',1:'type',2:'import',3:'func',4:'table',5:'memory',6:'global',7:'export',8:'start',9:'elem',10:'code',11:'data',12:'datacount'}
while i<len(d):
    id=d[i];n,j=leb(i+1);extra=''
    if id==0:
        l,k=leb(j);extra=d[k:k+l].decode()
    if id==3: c,k=leb(j);extra=f'funcs={c}'
    print(names.get(id,id),n,extra)
    i=j+n

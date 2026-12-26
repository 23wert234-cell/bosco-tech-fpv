#!/usr/bin/env python3
"""Snow for the ground of winter maps from CC0 scans of Poly Haven
(docs/LOOK.md): soft, crusted, and rolled by a machine (its ridges are drawn).

Usage: python3 -I tools/look_snow.py <scans of look_scans.py> <repository>/assets/look
Prints the mean brightness of each (`SNOWS` in src/look.rs).
"""
import sys
import numpy as np
from PIL import Image
from scipy.ndimage import gaussian_filter
D, O = sys.argv[1] + '/cc0_tex/', sys.argv[2] + '/'
def pic(p,m='RGB'): return np.asarray(Image.open(p).convert(m),float)
def flat(c): # no large spots
    b=gaussian_filter(c,60,mode='wrap'); return c*(c.mean()/np.maximum(b,1))**.9
def save(n,c,m,q=74,r=72):
    for a,s,k in ((np.repeat(c[...,None],3,-1),'c',q),(m,'n',r)):
        im=Image.fromarray(np.clip(a,0,255).astype(np.uint8)); im.save(f'{O}{n}_{s}.jpg',quality=k,subsampling=2,optimize=True)
        im.resize((im.width//2,)*2,Image.LANCZOS).save(f'{O}low/{n}_{s}.jpg',quality=k,subsampling=2,optimize=True)
    l=((c/255)**2).mean(); print(n,'mean',round(float(l),4),'kit',round(float(c.mean()/255),3))
def rs(a,n): 
    return np.asarray(Image.fromarray(np.clip(a,0,255).astype(np.uint8)).resize((n,n),Image.LANCZOS),float)
N=512
def scan(name,n=N):
    c,m,a=pic(D+name+'_c.jpg').mean(-1),pic(D+name+'_n.jpg'),pic(D+name+'_a.jpg')
    return rs(c,n),rs(m,n),rs(a,n)
c,m,a=scan('snow_02'); c=flat(c); c=205+(c-c.mean())*1.1
m[...,:2]=127.5+(m[...,:2]-m[...,:2].mean((0,1)))*1.2; m[...,2]=190+(a[...,1]-a[...,1].mean())*.5
save('snow',c,m)
soft=(c,m)
c,m,a=scan('snow_03',768); c=flat(c); c=196+(c-c.mean())*.75
m[...,:2]=127.5+(m[...,:2]-m[...,:2].mean((0,1)))*1.1; m[...,2]=180+(a[...,1]-a[...,1].mean())*.5
save('crust',c,m,66,62)
# ridges run along x, 24 on the picture
y=np.arange(N)/N*24; h=np.abs(np.sin(np.pi*y))**.7
rng=np.random.default_rng(5); w=gaussian_filter(rng.standard_normal((N,N)),(1.5,9),mode='wrap'); w/=w.std()
big=gaussian_filter(rng.standard_normal((N,N)),30,mode='wrap'); big/=big.std()
H=h[:,None]*(1+.16*w)*(.85+.15*big)
c,m=soft; c=200+(c-c.mean())*.7+(H-H.mean())*26
dy=(np.roll(H,-1,0)-np.roll(H,1,0)); dx=(np.roll(H,-1,1)-np.roll(H,1,1))
m=m.copy(); m[...,0]+= -dx*120; m[...,1]+= -dy*150
save('groom',c,m)

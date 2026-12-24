"""Propeller and motor loops. Run from the root with Python 3 + NumPy.

Made from how a quad sounds, without any recording: four rotors a little apart
in speed, shaft and blade-pass harmonics, wake noise chopped by the blades, and
the whine of the motors. Everything is periodic, so the loops close."""
from pathlib import Path
import wave
import numpy as np

SR = 44100
tau = 2*np.pi
OUT = Path('assets/audio')

def band(rng,n,shape):
    F=np.fft.rfftfreq(n,1/SR); s=shape(F)*(rng.normal(size=len(F))+1j*rng.normal(size=len(F))); s[0]=0
    x=np.fft.irfft(s,n); return x/x.std()
def slow(rng,n,fc): return band(rng,n,lambda F:np.exp(-(F/fc)**2))
def hump(lo,hi,tilt=0): # smooth band edges
    return lambda F:(1/(1+(lo/np.maximum(F,1))**4))*(1/(1+(F/hi)**4))**.5*np.maximum(F,50)**-tilt

def make(seed,T,harm,wash,wband,chop,whine,spread,wander):
    rng=np.random.default_rng(seed); n=int(T*SR); t=np.arange(n)/SR
    prop=np.zeros((n,2)); mot=np.zeros((n,2))
    for r,(d,pan) in enumerate(zip([-1,-.27,.38,1],[-.35,.35,-.2,.2])):
        f=round(200*(1+spread*d)*T)/T
        w=slow(rng,n,2.5)                       # speed wander from the flight controller
        ph=tau*f*t+wander*w*tau
        g=np.sqrt([(1-pan)/2,(1+pan)/2])
        x=np.zeros(n)
        for k,a in harm.items():
            am=1+.22*slow(rng,n,9)
            x+=a*am*np.sin(k*ph+rng.uniform(0,tau))
        blade=1+chop*np.sin(3*ph+rng.uniform(0,tau))+.4*chop*np.sin(6*ph+rng.uniform(0,tau))
        air=band(rng,n,hump(*wband))*blade*(1+.18*slow(rng,n,5))
        prop+=(x+wash*air)[:,None]*g
        m=np.zeros(n)
        for k,a in whine.items():
            m+=a*(1+.3*slow(rng,n,14))*np.sin(k*ph+.25*np.sin(ph)+rng.uniform(0,tau))
        m+=.35*band(rng,n,hump(3000,9000))*(1+.3*np.sin(ph))
        mot+=m[:,None]*g
    return prop,mot

def aw(x):
    n=len(x); F=np.maximum(np.fft.rfftfreq(n,1/SR),1); f2=F**2
    A=1.2589*(12194**2*f2**2)/((f2+20.6**2)*np.sqrt((f2+107.7**2)*(f2+737.9**2))*(f2+12194**2))
    return np.sqrt(np.mean([np.fft.irfft(np.fft.rfft(c)*A,n).std()**2 for c in x.T]))
def save(p,x):
    assert abs(x).max()<1,(p,abs(x).max())
    with wave.open(str(p),'wb') as w:
        w.setparams((x.shape[1],2,SR,0,'NONE','NONE')); w.writeframes(np.rint(x*32767).astype('<i2').tobytes())

def harmonics(shaft,blade,o):
    return {1:shaft,2:.55*shaft,3:blade,4:.18*shaft,5:.14*shaft,6:blade*o,
            9:blade*o**2,12:blade*o**3,15:blade*o**4,18:blade*o**5}

# '' up to 5 inch: sharp, strong whine. '_big' 7 inch, X-class and planes: smooth, deep
SETS={'':(66,dict(harm=harmonics(.45,1.1,.60),wash=.8,wband=(700,6000,.2),chop=.5,
                  whine={7:.3,14:.8,28:.35,42:.15},spread=.026,wander=.14)),
      '_big':(65,dict(harm=harmonics(.75,.8,.42),wash=1.0,wband=(350,3200,.35),chop=.35,
                      whine={7:.35,14:.5,21:.18,28:.12},spread=.017,wander=.10))}

for end,(seed,a) in SETS.items():
    p,m=make(seed,8,**a)
    m=m.mean(1,keepdims=True)
    # as loud as the ear hears it, with room left for the peaks
    for name,x,loud in (('rotor',p,.178),('motor',m,.13)):
        x=x*loud/aw(x)
        # start the loop where its ends meet best
        gap=abs(x-np.roll(x,1,0)).max(1)+abs(x).max(1)
        x=np.roll(x,-int(gap.argmin()),0)
        save(OUT/f'{name}{end}.wav',x*min(1,.88/abs(x).max()))

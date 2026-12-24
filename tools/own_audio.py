"""Run from the root with Python 3 + NumPy. No audio inputs. PCM for both players."""
from pathlib import Path
import wave
import numpy as np

rng = np.random.default_rng(85031)
out = Path('assets/audio')
out.mkdir(exist_ok=True)
tau = 2*np.pi
sr = 24000


def clock(seconds):
    return np.arange(round(seconds*sr))/sr


def noise(t, low, high):
    # Periodic turbulence: independent Fourier bins, smooth band edges.
    f = np.fft.rfftfreq(len(t), 1/sr)
    z = rng.normal(size=len(f)) + 1j*rng.normal(size=len(f))
    x = np.fft.irfft(z*f/(low+f)/(1+(f/high)**2)**1.5, n=len(t))
    return x/x.std()


def write(name, x, target, pan=False):
    if name.startswith(('motor', 'rotor', 'wind_', 'music_')):
        # Choose a quiet join on the periodic signal without changing its period.
        score = np.abs(x[:4096])+np.abs(np.roll(x,1)[:4096])
        x = np.roll(x,-int(score.argmin()))
    x = x-x.mean()
    x /= x.std()
    # Set RMS through a soft limiter, leaving headroom for resampling.
    lo, hi = 0., 3.
    for _ in range(17):
        gain = (lo+hi)/2
        y = .88*np.tanh(x*gain)
        if y.std() < target:
            lo = gain
        else:
            hi = gain
    assert abs(y.std()-target) < .001
    for suffix, side in ([('_L80',-.8),('_L40',-.4),('_C',0),('_R40',.4),('_R80',.8)] if pan else [('',0)]):
        samples = y[:,None]*np.sqrt([(1-side)/2,(1+side)/2]) if pan else y
        with wave.open(str(out/(name+suffix+'.wav')), 'wb') as w:
            w.setparams((2 if pan else 1,2,sr,0,'NONE','NONE'))
            w.writeframes(np.rint(samples*32767).astype('<i2').tobytes())


# A soft electric piano over slow suspended chords. Wrap every release and echo.
t = clock(48)
mix = np.zeros_like(t)
for bar, chord in enumerate([(38,57,61,64,66),(33,56,59,61,64),(35,54,57,61,62),
                             (31,54,57,59,62),(38,54,57,61,64),(40,55,59,62,66),
                             (35,54,57,62,66),(33,52,57,59,62)]*2):
    for k, note in enumerate(chord):
        u = (t-bar*3-.036*k)%48
        f = 440*2**((note-69)/12)
        env = (1-np.exp(-u/.32))*np.exp(-u/1.85)
        mix += env*(np.sin(tau*f*u)+.38*np.sin(tau*f*1.003*u)+.13*np.sin(tau*2*f*u))
    for k, delay in enumerate([.375,1.5,2.0625] if bar%4!=3 else [.75]):
        u = (t-bar*3-delay)%48
        f = 880*2**((chord[1+(bar+k*3+bar//8)%4]-69)/12)
        mix += .61*(1-np.exp(-u/.012))*np.exp(-u/.65)*np.sin(tau*f*u+.48*np.exp(-u/.14)*np.sin(tau*2*f*u))
write('music_menu',mix+.24*np.roll(mix,13500)+.14*np.roll(mix,27000),.275)

for i, band in enumerate(['5to30','30to50','50to70','70to110','110toEnd']):
    t = clock(20)
    gust = 1+.14*np.sin(tau*.35*t+i)+.09*np.sin(tau*.8*t)
    write('wind_'+band, gust*(noise(t,40,260+i*85)+(.09+i*.04)*noise(t,750,2400)),.304 if not i else .344)

sr = 44100
for name, seconds, freq, rms in [('rotor',12,201,.425),('motor',4,426,.141)]:
    t = clock(seconds)
    phase = tau*freq*t+.48*np.sin(tau*5*t)+.19*np.sin(tau*13*t)
    body = sum(np.sin(k*phase)/k**1.35 for k in range(1,7))
    wash = noise(t,135,1650)*(.72+.21*np.cos(phase))
    write(name,body+(.88 if name=='rotor' else .26)*wash,rms)

sr = 24000
for name, length, level, notes in [
    ('race_Start_Ready_3',.052,.266,[552]), ('race_Start_Go_3',.058,.20,[1250]),
    ('race_Finish',1.219,.202,[587,740,880,1175]), ('race_Fail_03',.11,.244,[311,147]),
    ('medal',1.219,.213,[784,1175,1568]), ('gate_chime',.3,.347,[932]),
    ('gate_best',.291,.387,[1175,1760]), ('arm_up',.462,.45,[330,494,660]),
    ('arm_dn',.3,.442,[440,220]), ('challenge_start',2.4,.315,[294,440,587]),
    ('challenge_win',3.125,.292,[392,494,587,988,784]),
    ('challenge_lose',2.268,.295,[370,330,247,185]),
    ('gate_blip',.09,.219,[880]), ('gate_blip_s2',.0802,.215,[988]),
    ('gate_blip_s4',.0714,.215,[1109]), ('ui_ratchet01',.1,.189,[1540]),
    ('ui_click',.081,.093,[720]), ('ui_click_b',.075,.157,[810]), ('ui_click_c',.065,.136,[960])]:
    t = clock(length)
    x = np.zeros_like(t)
    for i, f in enumerate(notes):
        u = np.maximum(0,t-i*length*.82/len(notes))
        phase = tau*f*u
        env = (1-np.exp(-u/.002))*np.exp(-u*len(notes)*1.7/length)
        x += env*(np.sin(phase)+.19*np.sin(2.003*phase)+.09*np.sin(3*phase))
    if name.startswith('ui'):
        x = x*.32+noise(t,800,4800)*np.exp(-85*t)
    write(name,x*np.clip(t/.001,0,1)*np.clip((length-t)/(.13*length),0,1),level)

for name, length, level, band, modes in [('dirt',.8,.213,550,[67,102]),
        ('metal',2,.403,3400,[173,387,721,1284,2137]),('glass',.15,.313,7400,[1987,3167,4210]),
        ('stop',.115,.378,970,[332,664])]:
    t = clock(length)
    u = t/length
    x = noise(t,90,band)*np.exp(-4*u)
    for f in modes:
        x += .42*np.sin(tau*f*t*(1-.46*u if name=='stop' else 1))*np.exp(-2.7*u)
    write(name,x*np.clip(t/.001,0,1)*np.clip((1-u)*8,0,1),level,name!='stop')

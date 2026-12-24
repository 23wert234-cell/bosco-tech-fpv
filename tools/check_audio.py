"""Render the listening page and numerical checks. Usage: python3 -I tools/check_audio.py OUTPUT"""
from pathlib import Path
import shutil
import sys
import wave
import numpy as np
from PIL import Image

out = Path(sys.argv[1])
folder = out/'own-audio'
folder.mkdir(exist_ok=True, parents=True)
html = ['<!doctype html><html lang="en"><meta charset="utf-8"><title>Bosco Tech sound check</title>',
        '<h1>Bosco Tech sound check</h1><p>New sounds only. Start at low volume. Flight layers play separately here at their file levels. In play, speed and throttle change the mix.</p>']
labels = {'rotor':'Propeller wash','motor':'Motor whine','rotor_big':'Propeller wash, big','motor_big':'Motor whine, big','music_menu':'Menu music',
          'dirt':'Ground impact','glass':'Camera break','metal':'Metal impact','stop':'Propeller stop',
          'ui_ratchet01':'Menu hover','gate_best':'Best gate time','arm_dn':'Disarm','arm_up':'Arm'}
for path in sorted(Path('assets/audio').glob('*.wav')):
    name = path.stem
    with wave.open(str(path)) as w:
        rate = w.getframerate()
        x = np.frombuffer(w.readframes(w.getnframes()),'<i2').reshape(-1,w.getnchannels())/32768.
    peak = np.abs(x).max()
    rms = np.sqrt(np.mean(x*x))
    assert 0 < rms < peak < .89, name
    mono = x.mean(axis=1)
    loop = name.startswith(('wind_', 'rotor', 'motor', 'music_'))
    seam = abs(mono[0]-mono[-1])/np.std(np.diff(mono))
    if loop:
        assert seam < 1, (name,seam)
    size = 1024 if loop else 256
    frames = np.lib.stride_tricks.sliding_window_view(mono,size)[::max(1,(len(mono)-size)//560)]
    spectrum = np.abs(np.fft.rfft(frames*np.hanning(size)))
    hz = np.fft.rfftfreq(size,1/rate)[np.argmax((spectrum**2).mean(axis=0))]
    assert hz > 0, name
    db = 20*np.log10(spectrum/spectrum.max()+1e-7)
    intensity = np.clip(1+db/72,0,1).T[::-1]
    pixels = np.stack((intensity**2,intensity,intensity**.55),axis=-1)
    Image.fromarray((255*pixels).astype('uint8')).resize((560,150)).save(folder/(name+'.png'))
    shutil.copyfile(path,folder/path.name)
    key,_,pan = name.partition('_')
    title = labels.get(name,labels[key]+' '+pan if key in ('dirt','metal','glass') else name.replace('_',' ').replace('toEnd','+').replace('to','–').title())
    metrics = f'{len(x)/rate:.4f} s · RMS {20*np.log10(rms):.2f} dBFS · peak {20*np.log10(peak):.2f} dBFS · strongest bin {hz:.0f} Hz'
    if loop:
        metrics += f' · seam step {seam:.2f} × RMS sample step'
    print(name,metrics)
    repeat = 'loop' if loop else ''
    html.append(f'<h2>{title}</h2><p>{metrics}</p><audio controls {repeat} preload="none" src="own-audio/{name}.wav"></audio> <img src="own-audio/{name}.png" alt="Spectrum, 0 to {rate//2} Hz bottom to top">')
(out/'sounds.html').write_text('\n'.join(html+['</html>']))

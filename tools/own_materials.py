"""Build tiled materials and two-sided gate signs. Python, Pillow and NumPy.
Only image inputs: the existing CC0 ambientCG surface set (see docs/ASSETS.md).
"""
from pathlib import Path
import numpy as np
from PIL import Image, ImageDraw

root = Path('assets')
rng = np.random.default_rng(9701)
# Palette targets in sRGB, relief contrast, base aggregate.
materials = {
    'ironmine': ((78,80,69),21,'gravel'), 'cement': ((130,128,134),16,'concrete'),
    'alpine': ((72,70,33),18,'turf'), 'luminy': ((126,89,52),22,'gravel'),
    'megabando': ((49,72,15),16,'turf'), 'specialbeef': ((134,168,68),24,'turf'),
    'odertwins': ((110,110,105),20,'gravel'), 'desert': ((96,69,47),12,'rock'),
    'chinacourse': ((144,145,142),19,'concrete'), 'stadium': ((133,124,89),19,'turf'),
    'forges': ((108,101,95),21,'gravel'), 'sancarlo': ((98,78,62),20,'rock'),
    'quarry': ((185,185,185),19,'gravel'), 'alizol': ((73,75,45),17,'turf'),
    'snow_road': ((178,177,175),12,'concrete'), 'cliff_wall': ((75,74,60),28,'rock'),
    'cliff_snow': ((201,201,200),26,'rock'),
}


def norm(x):
    return (x-x.mean())/x.std()


def field(width, height):
    # Wrap a two-pixel border before bicubic interpolation.
    a = np.pad(rng.normal(size=(height,width)).astype('f'),2,mode='wrap')
    b = Image.fromarray(a).resize((n,n),Image.Resampling.BICUBIC,box=(2,2,width+2,height+2))
    return norm(np.asarray(b))


for name, (rgb, contrast, base) in materials.items():
    n = 1024 if name.startswith('cliff') else 512
    turf = base=='turf'
    source = 'gravel' if turf else base
    tile = Image.open(root/'surface'/f'{source}.jpg').convert('L').resize((n,n))
    texture = norm(np.asarray(tile,dtype=float))
    texture = np.roll(texture, rng.integers(n,size=2), axis=(0,1))
    grain = field(n,n)
    mottling = field(9,9)+.7*field(29,29)
    relief = texture+.32*grain+.48*mottling+.42*field(94,94)
    if turf:
        relief = .44*relief+.52*grain+.75*field(380,103)+.5*field(220,170)
    if name.startswith('cliff'):
        relief += .55*field(16,78)+.34*field(6,30)
    if name=='snow_road':
        relief += .5*field(60,8)
    value = norm(relief)*contrast
    hue = np.array([4,-2,-3] if turf else [1.7,.25,-1.5])
    pixels = rgb+value[:,:,None]+mottling[:,:,None]*hue
    path = name if name.startswith(('snow','cliff')) else 'ground_'+name
    Image.fromarray(np.rint(pixels.clip(0,255)).astype('uint8')).save(root/f'{path}.png')

# Mirror-safe symbols: chevrons point to the centre from either approach;
# black and white checks identify the finish even without colour perception.
for finish in (False,True):
    img = Image.new('RGB',(1024,256),'#102030')
    draw = ImageDraw.Draw(img)
    accent = '#ffba32' if finish else '#24e6cc'
    for y in (0,236):
        draw.rectangle((0,y,1023,y+19),accent)
    if finish:
        for x in range(16):
            for y in range(4):
                if (x+y)%2:
                    draw.rectangle((128+48*x,32+48*y,175+48*x,79+48*y),'white')
    for side in (1,-1):
        for i in range(1 if finish else 4):
            x = 12+i*119
            draw.polygon([((a+x if side==1 else 1023-a-x),b) for a,b in
                          [(0,40),(55,40),(112,128),(55,216),(0,216),(57,128)]],
                         'white' if i%2 else accent)
    img.save(root/('end_gate.png' if finish else 'big_gate.png'))

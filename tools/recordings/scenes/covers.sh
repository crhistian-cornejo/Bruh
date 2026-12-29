#!/bin/sh
# Made-up cover art: grainy gradients, so nobody's real covers show up.
mkdir -p "$1/portadas" && "${PYTHON:-python3}" - "$1/portadas" <<'P' || exit 1
import sys, numpy as np
from PIL import Image
y, x = np.mgrid[-1:1:480j, -1:1:480j]
paletas = [((26,21,72),(91,67,248),(242,86,152),(255,146,43),(255,232,169)), ((8,40,60),(20,120,140),(90,200,180),(230,240,190),(255,250,230)), ((60,12,40),(170,30,70),(240,90,80),(250,170,110),(255,236,200))]
for i in range(18):
    z = [.45*np.cos(np.arctan2(y,x)*2+np.hypot(x,y)*3+i)+np.hypot(x,y)-.57, .73*x+.25*y+.42*np.cos(7*np.hypot(x,y)-x*4+i), .61*x+.56*y+.31*np.sin((y+i)*3.4+x*1.2+i)][i%3]
    a = np.stack([np.interp(z, [-.9,-.47,0,.33,.72], c) for c in np.array(paletas[i%3]).T], 2) + 7*np.random.default_rng(i).normal(size=(480,480,1))
    Image.fromarray(np.clip(a,0,255).astype('uint8')).save(f"{sys.argv[1]}/c{i+1:02}.jpg", quality=90)
P

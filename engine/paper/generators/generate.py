"""Generate display and 16-bit simulation maps without source photographs."""
from pathlib import Path
import sys
import numpy as np
from PIL import Image
import xuan
from grain import grain_map, weave
from gold import CURVES, DEFAULT_GRADE, decorate
sys.path.insert(0,str(Path(__file__).resolve().parents[1]))
from paper import paper
def generate(preset,dest,seed=4120,n=2000,grade=DEFAULT_GRADE):
 dest=Path(dest)
 _sheet('xuan' if preset == 'gold' else preset, dest, seed, n)
 height=np.asarray(Image.open(dest/'rice-height.png'))
 fibres=grain_map(height,preset,seed)
 fibres.tofile(dest/'grain.bin')
 sheet=dest/'rice-paper.png'
 surface=weave(np.asarray(Image.open(sheet)), fibres)
 if preset == 'gold':
  surface=decorate(surface, seed, grade, fibres)
 Image.fromarray(surface).save(sheet)

def _sheet(preset,dest,seed,n):
 xuan.generate(preset,dest,n=n,seed=seed)
 if preset in ("cotton","fine","felt"): return
 _,h=paper(n=n,seed=seed)
 old=(h*65535).round().astype('uint16').astype(float)/65535
 local=np.asarray(Image.open(dest/'rice-height.png'),float)/65535
 z=.8*old+.2*local
 z=.5+.133*(z-z.mean())/z.std()
 Image.fromarray((np.clip(z,0,1)*65535).round().astype('uint16')).save(dest/'rice-height.png')
if __name__=='__main__':
 import argparse
 p=argparse.ArgumentParser(description=__doc__)
 p.add_argument('preset',choices=['soft','xuan','gold','yunlong','cotton','fine','felt']);p.add_argument('folder');p.add_argument('--seed',type=int,default=4120)
 p.add_argument('--grade', type=int, choices=tuple(CURVES), help='Gold Fleck Xuan levels curve, 1 (soft) to 4 (strong)')
 a=p.parse_args()
 if a.grade is not None and a.preset != 'gold': p.error('--grade applies only to gold')
 generate(a.preset,a.folder,a.seed,grade=a.grade or DEFAULT_GRADE)

# GLOSSARY
# generate writes a stock’s display and simulation maps.

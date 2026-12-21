"""Periodic procedural Xuan papers. Source photographs are never sampled at runtime."""
import numpy as np
from scipy.ndimage import gaussian_filter
from PIL import Image
from pathlib import Path
import json,sys
def norm(a):
 return (a-a.mean())/max(a.std(),1e-7)
def fields(n,seed,coarse):
 r=np.random.default_rng(seed)
 def g(s):return norm(gaussian_filter(r.standard_normal((n,n),dtype=np.float32),s,mode='wrap'))
 def fibres(density,scale,blur):
  q=np.zeros((n,n),np.float32)
  for batch in range(0,int(n*n*density),512):
   num=min(512,int(n*n*density)-batch)
   a=r.uniform(0,np.pi,(num,1));p=r.uniform(0,n,(2,num,1));length=r.lognormal(np.log(scale),.45,(num,1)).clip(3,scale*3)
   t=np.linspace(0,1,int(scale*4))[None,:];u=t*length
   v=length*(np.sin(np.pi*t)*r.normal(0,.11,(num,1))+np.sin(2*np.pi*t)*r.normal(0,.033,(num,1))+np.sin(4*np.pi*t)*r.normal(0,.008,(num,1)))
   x=p[0]+u*np.cos(a)-v*np.sin(a);y=p[1]+u*np.sin(a)+v*np.cos(a)
   m=length/t.size*r.uniform(.3,1.4,(num,1))*np.sin(np.pi*t)**.55
   X=np.floor(x).astype(int);Y=np.floor(y).astype(int)
   for i in (0,1):
    for j in (0,1):
     np.add.at(q,((Y+j)%n,(X+i)%n),m*abs(1-i-(x-X))*abs(1-j-(y-Y)))
  return norm(gaussian_filter(q,blur,mode='wrap'))
 micro=g(.32); pulp=g((1.35,.83)); floc=g(4.0); cloud=g(9.5);broad=g(27)
 # Integral cycle counts, gently distorted by a periodic field.
 y,x=np.ogrid[:n,:n]
 phase=2*np.pi*(x*round(n/5.3)+y*round(n/43))/n+.48*cloud+.12*floc
 laid=norm(np.cos(phase).astype('f')*(.85+.26*cloud))
 if coarse:
  # Waviness in the mat should not read as an overlaid regular textile.
  laid=norm(.29*laid+.71*g((1.8,.40)))
 short=fibres(.0032,10,.61)
 long=fibres(.00057 if coarse else .00031,36 if coarse else 22,.55)
 dots=fibres(.00058,3,.7)
 return np.stack([micro,pulp,floc,cloud,broad,laid,short,long,dots])
def generate(mode,folder,n=2000,seed=4120):
 cfg=json.loads(Path(__file__).with_name('presets.json').read_text())[mode]
 if mode in ('fine','cotton','felt'):
  from coldpress import fields as press
  f=press(n,seed,mode)
 else:
  f=fields(n,seed,mode=='yunlong')
 a=np.tensordot(np.array(cfg['weights'],dtype='f'),f,axes=1)
 shade=norm(a)*cfg['contrast']
 rgb=np.clip(np.array(cfg['base'],dtype='f')+shade[:,:,None],0,255).round().astype('uint8')
 # Relief shares physical structure with reflected light, but not its full contrast.
 h=norm(.24*norm(a)+.34*f[0]+.18*f[1]+.15*f[2]-.065*f[6]-.04*f[7]+.35*norm(gaussian_filter(np.random.default_rng(seed+57).standard_normal((n,n),dtype=np.float32),.61,mode='wrap')))
 if mode in ("fine","cotton","felt"):
  h=norm(.62*norm(a)+.34*f[1]-.19*f[6]+.22*f[0])
 height=np.clip(.5+.133*h,0,1)
 out=Path(folder);out.mkdir(exist_ok=True,parents=True)
 Image.fromarray(rgb).save(out/'rice-paper.png')
 Image.fromarray((height*65535).round().astype('uint16')).save(out/'rice-height.png')
if __name__=='__main__':generate(sys.argv[1],sys.argv[2])

# GLOSSARY
# norm centres a field. fields creates pulp and fibres. generate applies the preset.

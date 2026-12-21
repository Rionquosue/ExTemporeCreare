"""Deterministic tileable paper, generated from scratch. NumPy, SciPy, Pillow."""
import numpy as np
from scipy.ndimage import gaussian_filter
from PIL import Image
def paper(n=2000,seed=4120):
 r=np.random.default_rng(seed)
 def norm(f):return (f-f.mean())/max(f.std(),1e-7)
 def noise(s):return norm(gaussian_filter(r.standard_normal((n,n),dtype=np.float32),s,mode='wrap'))
 def fibres(count,lo,hi,sigma):
  field=np.zeros((n,n),np.float32)
  for _ in range(count):
   x,y=r.uniform(0,n,2); ang=r.uniform(0,np.pi); length=r.uniform(lo,hi)
   t=np.linspace(0,1,int(2*length)+1);u=t*length
   v=np.sin(np.pi*t)*r.normal(0,length*.065)+np.sin(2*np.pi*t)*r.normal(0,length*.018)
   xx=x+u*np.cos(ang)-v*np.sin(ang);yy=y+u*np.sin(ang)+v*np.cos(ang)
   mass=np.sin(t*np.pi)**.55*r.uniform(.25,1)*.5
   for a in (0,1):
    for b in (0,1):
     np.add.at(field,((np.floor(yy).astype(int)+n+b)%n,(np.floor(xx).astype(int)+n+a)%n),mass*abs(1-a-xx%1)*abs(1-b-yy%1))
  return gaussian_filter(field,sigma,mode='wrap')
 pulp=.6*noise(24)+.65*noise(6)+.48*noise(1.8)
 short=fibres(int(n*n*.004),5,28,.65)
 long=fibres(int(n*n*.00043),26,104,.82)
 speck=fibres(int(n*n*.00014),1.6,7,1)
 tooth=noise(.55)
 shade=2.1*pulp+2*tooth+5*(short-short.mean())-10*(long-long.mean())-37*speck
 rgb=np.clip(np.array([230,227,220],np.float32)+shade[:,:,None]-speck[:,:,None]*[0,12,22],0,255)
 relief=np.clip(.5+.09*pulp+.095*tooth+.2*(short-short.mean())-.32*(long-long.mean()),0,1)
 return rgb.round().astype('uint8'),relief
if __name__=='__main__':
 rgb,height=paper();Image.fromarray(rgb).save('rice-paper.png');Image.fromarray((height*65535).round().astype('uint16')).save('rice-height.png')
 for a in [rgb.mean(2),height]:
  print('mean, std, seam x/y, internal x/y',a.mean(),a.std(),abs(a[0]-a[-1]).mean(),abs(a[:,0]-a[:,-1]).mean(),abs(np.diff(a,axis=0)).mean(),abs(np.diff(a,axis=1)).mean())

# GLOSSARY
# paper generates the periodic pulp relief shared by the Xuan stocks.

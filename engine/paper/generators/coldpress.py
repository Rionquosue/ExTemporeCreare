"""Periodic pressed pulp with angled felt impressions and recessed pits."""
import numpy as np
from scipy.ndimage import gaussian_filter
from xuan import norm

def fields(n, seed, kind):
    rng = np.random.default_rng(seed)
    def noise(width):
        return norm(gaussian_filter(rng.standard_normal((n,n),dtype='f'),width,mode='wrap'))
    y,x = np.ogrid[:n,:n]
    scale = dict(cotton=6.8, fine=4.4, felt=5.6)[kind]
    def ridge(dx, dy):
        phase = (2*np.pi/n)*(round(n*dx/scale)*x + round(n*dy/scale)*y)
        return norm(np.cos(phase+1.45*noise(3)+.24*noise(.95)).astype('f'))
    tooth = noise((1.65,.66))
    felt = ridge(1,.52)
    pits = np.maximum(0, tooth+.45*felt)**2
    return np.stack([noise(.32), tooth, noise(2.2), noise(6), felt, ridge(-.58,1),
                     norm(pits), norm(np.roll(tooth,1,1)-tooth), noise((2.6,.29))])

# GLOSSARY
# fields generates the periodic grain and compression marks of cold press.

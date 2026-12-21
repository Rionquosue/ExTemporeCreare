"""Simulation-only crossed fibre beds. No display pixels are modified."""
import numpy as np
from scipy.ndimage import gaussian_filter

# Width of the two orientation distributions, in dx/dy. All favour up/down.
SLOPES = {"soft": (.24,.47), "xuan": (.22,.45), "yunlong": (.31,.64),
          "cotton": (.35,.65), "fine": (.30,.57), "felt": (.38,.70)}

def grain_map(height, stock, seed=4120):
    """Two little-endian words per cell. X/Y (6), Z/Y (5), relative size (5)."""
    if stock == 'gold':
        stock = 'xuan'
    rng = np.random.default_rng(seed + 1741)
    def unit(a):
        return (a - a.mean()) / max(a.std(), 1e-6)
    def field(y, x):
        return unit(gaussian_filter(rng.standard_normal(height.shape, dtype='f'),
                                    (y,x), mode='wrap'))
    h = unit(height.astype('f'))
    mat = unit(gaussian_filter(h, (3.1,1.0), mode='wrap'))
    lean = .11 * field(21, 9)
    packed = np.empty((*h.shape, 2), dtype='<u2')
    for layer, spread in enumerate(SLOPES[stock]):
        # Independent corrugations at two depths. Use a periodic derivative
        # along the local fibre so slopes stay continuous through tile edges.
        bed = .55 * mat + field(3.6,1.8)
        slope = lean + spread * field(7.5,1.55)
        dz = np.roll(bed,-1,0) - np.roll(bed,1,0)
        dz += slope * (np.roll(bed,-1,1) - np.roll(bed,1,1))
        depth = .23 * unit(dz)
        size = np.clip(.5 + .145*field(5.5,1.4) + .095*mat, 0, 1)
        x = np.rint(np.clip(slope*20,-31,31)+31).astype('<u2')
        z = np.rint(np.clip(depth*20,-15,15)+15).astype('<u2')
        packed[:,:,layer] = x | (z << 6) | (np.rint(size*31).astype('<u2') << 11)
    return packed


def weave(rgb, packed):
    """Comb some pulp along both local tangents, before applying decorative foil."""
    from scipy.ndimage import map_coordinates
    shade = rgb[:,:,1].astype('f')
    y,x = np.ogrid[:shade.shape[0],:shade.shape[1]]
    y,x = y.astype('f'),x.astype('f')
    aligned = np.zeros_like(shade)
    density = np.zeros_like(shade)
    # Follow short runs of each bed. Large, shallow bundles are more visible.
    for layer, weight in ((0,.65),(1,.35)):
        word = packed[:,:,layer]
        slope = ((word & 63).astype('f')-31)*.05
        depth = (((word >> 6)&31).astype('f')-15)*.05
        size = (word >> 11).astype('f')/31
        step = (1.1+1.8*size)/np.sqrt(1+slope*slope+depth*depth)
        strand = shade*3
        for offset in (-2,-1,1,2):
            dy = offset*step
            sample = map_coordinates(shade, (y+dy,x+slope*dy), order=1, mode='grid-wrap')
            strand += (3-abs(offset))*sample
        aligned += weight * strand/9
        density += weight * (size-.5)/(1+depth*depth)
    # Preserve the stock's mean brightness and contrast. Surface structure
    # remains mostly independent of the hidden transport map.
    spread = max(shade.std(), 1e-6)
    # The height field already makes thick bundles brighter. Remove that
    # incidental linear trend before mixing in a small, consistent cue.
    tone = .68*shade + .32*aligned
    cue = (density-density.mean())/max(density.std(),1e-6)
    mixed = tone + (.16*spread - np.mean((tone-tone.mean())*cue))*cue
    mixed = (mixed-mixed.mean())*(spread/max(mixed.std(),1e-6))+shade.mean()
    return np.clip(rgb+(mixed-shade)[:,:,None],0,255).round().astype('uint8')

# GLOSSARY
# grain_map packs paired tangents and sizes. weave aligns the visible pulp with them.

"""Gold-flecked Xuan. Metal changes reflected colour only."""
import numpy as np
from scipy.ndimage import gaussian_filter
from PIL import Image, ImageDraw

# Long-axis spans on the 2000 px reference canvas, rounded from the
# 5th, median and 99th percentiles of isolated, visible components.
GRAIN = (3, 5, 16)
PULP = (3, 8, 27)
FOIL = (5, 10, 22)

def grain_band(values, spans):
    """Periodic band-pass with tapered shoulders and no out-of-band modes."""
    n = values.shape[0]
    freq = np.hypot(np.fft.fftfreq(n)[:, None], np.fft.rfftfreq(n)).astype('f')
    # A dark feature occupies half a cycle. Require at least one minimum
    # span per full cycle to suppress pixel-scale alternating noise.
    low, middle, high = .5/spans[2], 1/spans[1], 1/spans[0]
    rising = np.clip((freq-low) / min(low, middle-low), 0, 1)
    falling = np.clip((high-freq) / (high-middle), 0, 1)
    weight = np.sin(.5*np.pi*np.minimum(rising,falling))**2
    return np.fft.irfft2(np.fft.rfft2(values)*weight, s=values.shape).astype('f')

# Monotone levels curves in luminance offsets from the paper midpoint.
# The shoulders roll off before the foil is added, preserving its colour.
LEVELS = (-48, -18, -8, -3, 0, 3, 8, 18, 48)
CURVES = {
    1: (-32, -12, -5, -1.8, 0, 1.9, 5, 10, 16),
    2: (-40, -17, -7, -2.4, 0, 2.4, 6, 13, 19),
    3: (-48, -22, -9, -2.8, 0, 2.8, 7, 15, 22),
    4: (-56, -27, -12, -3.8, 0, 3.5, 9, 18, 25),
}
DEFAULT_GRADE = 4

def decorate(base, seed, grade=DEFAULT_GRADE, fibres=None):
    rng = np.random.default_rng(seed + 723)
    n = base.shape[0]
    def field(sigma):
        z = gaussian_filter(rng.standard_normal((n, n), dtype=np.float32), sigma, mode="wrap")
        return (z - z.mean()) / z.std()

    # Soften the bleached pulp and add narrow, broken fibre shadows.
    g = gaussian_filter(base[:, :, 1].astype('f'), 1.03, mode="wrap")
    fibre = field((1.72, .94))
    relief = 2.30 * (g - g.mean()) / g.std() + 1.5 * fibre
    relief -= 6.0 * np.maximum(-fibre - 1.45, 0)**2
    relief += .72 * field(15)

    # Sheet formation varies in broad patches. Dense flocs show more tooth,
    # dark fibre bundles and occasional soft-edged islands of unbleached pulp.
    # Independent seed keeps the foil pattern stable as the pulp changes.
    original_rng = rng
    rng = np.random.default_rng(seed + 2891)
    mass = field((92, 68))
    floc = field((7, 7))
    tooth = np.clip(.78 + .32 * mass + .17 * floc, .48, 1.65)
    bundles = np.maximum(field((5.2, 1.3)) + .32 * floc - 1.65, 0)
    knots = np.maximum(field((6.5, 4.0)) + .45 * floc - 2.18, 0)
    # Sheet thickness is a separate low-frequency wash. Keep a floor on
    # grain amplitude and band-limit after modulation and nonlinear shaping.
    fine = grain_band(relief * tooth, GRAIN)
    pulp = grain_band(.55 * floc - 6.7 * bundles**1.6 - 11.0 * knots**1.4, PULP)
    # One broad, vertically stretched octave sets the footprint of a bundle.
    # Clamp both ends, then ease the transition to avoid hard patch outlines.
    zone = np.clip((field((36, 11)) + .12) / 1.13, 0, 1)
    zone = zone * zone * (3 - 2 * zone)
    # Short broken strands share a longer envelope. Keep a quiet grain floor
    # outside it and leave the foil stream and the transport maps untouched.
    strand = field((7, 1.35))
    ridge = np.roll(strand, 2, axis=1) - strand
    strand = grain_band(1.5 * ridge - 5.1 * np.maximum(strand - .75, 0)**1.5, PULP)
    detail = (.40 + .74 * zone) * fine + (.44 + .84 * zone) * pulp
    relief = detail + zone * strand + 1.30 * mass + 1.46 * floc
    rng = original_rng
    relief = np.interp(relief, LEVELS, CURVES[grade]).astype("f")
    rgb = np.array([226, 222, 219], dtype='f') + relief[:, :, None]

    if fibres is not None:
        from grain import weave
        rgb = weave(rgb, fibres).astype('f')

    # A torn fragment has angular edges, a dull folded side and a bright facet.
    # Rasterise locally at triple resolution, wrapping the footprint across seams.
    def shard(cx, cy, radius, metal):
        angle = rng.uniform(0, 2*np.pi)
        a, b = np.cos(angle), np.sin(angle)
        t = np.arange(7) * (2*np.pi/7) + rng.uniform(-.24,.24,7)
        r = rng.uniform(.48,1.45,7)*radius
        u, v = r*np.cos(t), r*np.sin(t)*rng.uniform(.27,.84)
        points = np.column_stack((a*u-b*v, b*u+a*v))
        lo, _, hi = FOIL if metal else GRAIN
        # Bound the actual polygon, including its random elongation.
        extent = np.ptp(points,axis=0).max()
        span = np.clip(extent,lo,hi)
        points *= span / extent
        w = int(np.ceil(np.abs(points).max())) + 1
        y, x = np.mgrid[-w:w+1, -w:w+1]
        mask = Image.new("L", (3*(2*w+1),)*2)
        ImageDraw.Draw(mask).polygon([tuple(p) for p in ((points+w+.5)*3)], fill=255)
        alpha = np.asarray(mask.resize((2*w+1,)*2, Image.Resampling.BOX),dtype='f')/255
        side = ((x*a+y*b)/radius + rng.uniform(-.4,.4))
        if metal:
            tone = np.where(side[:,:,None] > 0, [242,233,202], [190,180,143])
            tone = np.where((abs(side)<.13)[:,:,None], [252,244,226], tone)
        else:
            tone = np.array([169,160,149])
        idx = ((y+cy)%n, (x+cx)%n)
        mix = alpha[:,:,None]*rng.uniform(.42,.92)
        rgb[idx] += mix*(tone-rgb[idx])

    for _ in range(round(n*n*.00018)):
        x, y = rng.integers(n,size=2)
        shard(x,y,rng.uniform(1,3.7),False)
    for _ in range(round(n*n*.000019)):
        x, y = rng.integers(n,size=2)
        for i in range(1+rng.poisson(.73)):
            dx,dy = rng.normal(0,23,2).astype(int) if i else (0,0)
            shard(x+dx,y+dy,rng.uniform(3.8,10.0),True)
    return np.clip(rgb,0,255).round().astype('uint8')

# GLOSSARY
# decorate adds visible fibre, pulp and foil to the Fine Xuan sheet.

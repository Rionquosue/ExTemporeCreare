"""Run with NumPy, SciPy and Pillow to rebuild the bundled paper maps."""
import json
from pathlib import Path
from tempfile import TemporaryDirectory
import numpy as np
from PIL import Image
from generate import generate

root = Path(__file__).resolve().parent
target = root.parents[1] / 'crates/doc/src/paper'
with TemporaryDirectory() as tmp:
    for name in json.loads((root / 'presets.json').read_text()):
        generate(name, tmp, n=512)
        maps = root.parents[1] / 'crates/engine/src/cmd/rasterpaint/inkflow/maps'
        maps.mkdir(parents=True, exist_ok=True)
        (maps / (name+'.bin')).write_bytes((Path(tmp)/'grain.bin').read_bytes())
        rgb = np.asarray(Image.open(Path(tmp) / 'rice-paper.png'))
        height = np.asarray(Image.open(Path(tmp) / 'rice-height.png'))
        # Interleave green reflectance and relief. Warmth is constant per stock.
        np.stack([rgb[:,:,1],height >> 8],axis=-1).astype('uint8').tofile(target / (name+'.bin'))

# Use a longer repeat for the scattered foil while retaining the Fine Xuan relief.
from gold import decorate
green = np.fromfile(target / 'xuan.bin', np.uint8).reshape(512,512,2)[:,:,0]
base = np.tile(green, (2,2))
fibres = np.fromfile(maps / 'xuan.bin', '<u2').reshape(512,512,2)
decorate(base[:,:,None].repeat(3,axis=2), 4120, fibres=np.tile(fibres,(2,2,1))).tofile(target / 'gold.rgb')

# GLOSSARY
# target holds baked seamless tiles for the engine.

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
        rgb = np.asarray(Image.open(Path(tmp) / 'rice-paper.png'))
        height = np.asarray(Image.open(Path(tmp) / 'rice-height.png'))
        # Interleave green reflectance and relief. Warmth is constant per stock.
        np.stack([rgb[:,:,1],height >> 8],axis=-1).astype('uint8').tofile(target / (name+'.bin'))

# GLOSSARY
# target holds baked seamless tiles for the engine.

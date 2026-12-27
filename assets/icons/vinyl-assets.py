"""Generate native mask sources using resvg-py 0.6.0 and Pillow."""
from pathlib import Path
import io
import xml.etree.ElementTree as ET

import resvg_py
from PIL import Image

root = Path(__file__).parent
ns = '{http://www.w3.org/2000/svg}'
ET.register_namespace('', ns[1:-1])
svg = ET.parse(root / 'vinyl-glow.svg').getroot()
progress = svg.find(f"{ns}g[@id='progress']")
glint = progress.find(f"{ns}g[@id='glint']")
svg.remove(progress)


def render():
    png = resvg_py.svg_to_bytes(svg_string=ET.tostring(svg, encoding='unicode'))
    return Image.open(io.BytesIO(png)).getchannel('R')


base = render()
base.crop((192, 97, 288, 193)).save(root / 'vinyl-disc.png')
base.crop((126, 220, 354, 247)).save(root / 'vinyl-name.png')
svg.remove(svg.find(f'{ns}g'))
glint.attrib.update(transform='translate(20 12)', opacity='1')
for child in list(glint):
    if child.tag.startswith(ns + 'animate'):
        glint.remove(child)
svg.append(glint)
render().crop((0, 0, 40, 24)).save(root / 'vinyl-glint.png')

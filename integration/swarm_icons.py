"""Derive the Swarm marks from the white pen stroke in Freehand's installed favicon."""
import re
from xml.etree import ElementTree

HEX = 'M20.5 1Q23.5 -.7 26.5 1L41 9.3Q44 11 44 14.5V31Q44 34.5 41 36.2L26.5 44.5Q23.5 46.2 20.5 44.5L6 36.2Q3 34.5 3 31V14.5Q3 11 6 9.3Z'
SQUARE = 'M13 1H31Q43 1 43 13V31Q43 43 31 43H13Q1 43 1 31V13Q1 1 13 1Z'
SHIELD = 'M20 1Q22 0 24 1L41 7Q43 8 43 11V21Q43 36 22 46Q1 36 1 21V11Q1 8 3 7Z'


def marks(favicon):
    stroke = ElementTree.parse(favicon).find("{*}path[@fill='#FFFFFF']")
    if stroke is None or not re.fullmatch(r'[MLQZ0-9.\s-]+', stroke.get('d', '')):
        raise ValueError('Unexpected Freehand favicon path')
    # Shapes and secondary marks remain distinct when the colours cannot be seen.
    variants = {
        'swarm': ('#ff713c #ef357c #913df8 #219efa', HEX, '''<g fill="#fff" stroke="#6831d8" stroke-width="1.5" stroke-linejoin="round">
          <path d="M39 4l6 3.5v7L39 18l-6-3.5v-7zM39 18l6 3.5v7L39 32l-6-3.5v-7z"/></g>'''),
        'lead': ('#ff9742 #ff426f #c432de #5966ff', SQUARE, '''<circle cx="37" cy="37" r="10.2" fill="#ffcf57" stroke="#53255c" stroke-width="1.5"/>
          <path d="M30 33l4.5 3L37 31l2.5 5 4.5-3-2 7H32zM33 42h8" fill="#3e2044" stroke="#3e2044" stroke-width="1.15" stroke-linejoin="round" stroke-linecap="round"/>'''),
        'worker': ('#19c8ed #2c82ff #574ce7 #8a41e8', HEX, '''<circle cx="37" cy="37" r="10.2" fill="#151e45" stroke="#84eaff" stroke-width="1.5"/>
          <path d="M35 33l-4 4 4 4m4-8 4 4-4 4" stroke="#b5f6ff" stroke-width="2.5" stroke-linecap="round" stroke-linejoin="round" fill="none"/>'''),
        'verifier': ('#37dfa5 #00ae9c #047c98 #2455bd', SHIELD, '''<circle cx="37" cy="37" r="10.2" fill="#96ffce" stroke="#084d54" stroke-width="1.5"/>
          <path d="M31.8 37.3l3.5 3.6 7-8" stroke="#084d54" stroke-width="3" stroke-linecap="round" stroke-linejoin="round" fill="none"/>'''),
    }
    for role,(palette,shape,badge) in variants.items():
        stops = ''.join(f'<stop offset="{offset}%" stop-color="{color}"/>'
                        for offset,color in zip((0,32,69,100),palette.split()))
        yield f'swarm-{role}.svg', f'''<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 48 48" width="48" height="48">
  <title>Freehand Swarm · {role.title()}</title>
  <defs><linearGradient id="ink" x1="0" y1="0" x2=".72" y2="1">{stops}</linearGradient></defs>
  <path fill="url(#ink)" d="{shape}"/>
  <path fill="white" transform="translate(-1 -1) scale(.089)" d="{stroke.get('d')}"/>
  {badge}
</svg>\n'''

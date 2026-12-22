"""Single-stroke initials. Coordinates are on a width 4 by height 6 grid."""

import itertools
from math import atan2, degrees, hypot

import manifold3d as m

# Each two digits describe one x,y pair. Spaces raise the pen.
GLYPHS = {
    "A": "002640 1232",
    "B": "00063645443303 3342413000",
    "C": "46060040",
    "D": "00062644422000",
    "E": "46060040 0333",
    "F": "000646 0333",
    "G": "460600404323",
    "H": "0006 0343 4640",
    "I": "0646 2620 0040",
    "J": "0646413001",
    "K": "0006 0346 1340",
    "L": "060040",
    "M": "0006234640",
    "N": "00064046",
    "O": "0006464000",
    "P": "0006464303",
    "Q": "0105163645413001 2240",
    "R": "0006464303 2340",
    "S": "460603434000",
    "T": "0646 2620",
    "U": "060110304146",
    "V": "062046",
    "W": "0600234046",
    "X": "0046 0640",
    "Y": "062346 2320",
    "Z": "06460040",
    "0": "100105163645413010",
    "1": "142620 1030",
    "2": "064643030040",
    "3": "06464000 1343",
    "4": "060242 4640",
    "5": "460603434000",
    "6": "460600404303",
    "7": "064610",
    "8": "0006464000 0343",
    "9": "004046060343",
}


def engrave(label, top):
    """1.2 mm wide recessed lines, centered and upright from the index mark."""
    strokes = []
    for index, letter in enumerate(label):
        offset = (index - (len(label) - 1) / 2) * 8
        for line in GLYPHS[letter].split():
            points = [
                (offset + (int(x) - 2) * 1.35, (int(y) - 3) * 1.35)
                for x, y in zip(line[::2], line[1::2])
            ]
            for (x, y), (u, v) in itertools.pairwise(points):
                length = hypot(u - x, v - y)
                bar = m.Manifold.cube((length + 0.65, 1.2, 1.6), center=True)
                strokes.append(
                    bar.rotate((0, 0, degrees(atan2(v - y, u - x)))).translate(
                        ((u + x) / 2, (v + y) / 2, top + 0.2)
                    )
                )
    return m.Manifold.batch_boolean(strokes, m.OpType.Add).rotate((0, 0, 90))

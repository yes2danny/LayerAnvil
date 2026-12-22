"""Collectible figures built from the same editable solids as the shape editor."""

from .shapes import AMBER, CORAL, CREAM, INK, color, number, shape


def creature(p):
    height = number(p["height"], 35, 135, "Height")
    ears = p["ears"]
    accessory = p["accessory"]
    if ears not in ("leaf", "round", "point", "flop") or accessory not in (
        "sprout",
        "horn",
        "none",
        "tuft",
    ):
        raise ValueError("Unknown creature feature.")
    coat = color(p["color"])
    face = p["face"]
    if face not in ("bright", "resting", "curious"):
        raise ValueError("Unknown expression.")
    items = []

    def blob(name, size, pos, paint=coat, rotation=(0, 0, 0), kind="sphere"):
        items.append(shape(name, kind, size, pos, paint, rotation))

    blob("Plinth", (44, 37, 3.6), (0, 0, 1.8), INK, kind="cylinder")
    blob("Body", (34, 29, 33), (0, 1, 18))
    blob("Belly", (23, 10, 22), (0, -9, 16), CREAM)
    blob("Head", (43, 34, 34), (0, -1, 39))
    for s, side in ((-1, "Left"), (1, "Right")):
        blob(side + " foot", (14, 17, 9), (s * 10, -8, 6), CREAM)
        blob(side + " paw", (10, 11, 17), (s * 14, -6, 19), coat, (20, -s * 23, 0))
        if ears == "leaf":
            blob(side + " ear", (11, 8, 24), (s * 13, 1, 55), coat, (0, 23 * s, 0))
            blob(
                side + " inner ear",
                (6, 4.5, 16),
                (s * 14, -1.2, 56),
                CORAL,
                (0, 23 * s, 0),
            )
        if ears == "round":
            blob(side + " ear", (16, 11, 16), (s * 15, 1, 50))
            blob(side + " inner ear", (10, 5, 10), (s * 15, -2.8, 51), CREAM)
        if ears == "point":
            blob(
                side + " ear",
                (17, 14, 19),
                (s * 14, 0, 52),
                coat,
                (-4, s * 15, 0),
                "cone",
            )
            blob(
                side + " inner ear",
                (10, 5, 12),
                (s * 14, -4, 51),
                CORAL,
                (0, s * 15, 0),
                "cone",
            )
        if ears == "flop":
            blob(side + " ear", (11, 14, 27), (s * 20, -0.5, 37), coat, (8, -12 * s, 0))
        if face == "resting":
            blob(
                side + " eyelid",
                (6, 2.4, 1.6),
                (s * 8, -16.6, 40),
                INK,
                (0, 9 * s, 14 * s),
            )
        else:
            blob(side + " eye", (6.6, 4, 8.5), (s * 8, -16.35, 41), INK, (0, 0, 16 * s))
            blob(
                side + " glint",
                (2.25, 1.65, 2.4),
                (s * 8 - 0.65, -18.0, 42.4),
                "#ffffff",
            )
        blob(
            side + " cheek",
            (6, 2.7, 3.4),
            (s * 12, -14.45, 35.6),
            CORAL,
            (0, -s * 8, s * 24),
        )
    blob("Nose", (4, 2.7, 2.5), (0, -17.9, 38), INK)
    if face == "curious":
        blob("Mouth", (3.6, 2.2, 4), (0, -17.3, 34), INK)
    else:
        for s in (-1, 1):
            blob(
                "Smile", (4.3, 1.7, 1.45), (s * 1.6, -17.55, 35.2), INK, (0, s * 16, 0)
            )
    if accessory == "sprout":
        blob("Stem", (3.8, 4, 9), (0, 1, 57), "#297761")
        for s in (-1, 1):
            blob("Leaf", (13, 6.8, 5.6), (4.6 * s, 1, 61), "#82c84c", (0, -s * 27, 0))
    if accessory == "horn":
        blob("Horn", (10, 10, 16), (0, -2, 60), CREAM, (5, 0, 0), "cone")
    if accessory == "tuft":
        for s in (-1, 0, 1):
            blob(
                "Tuft", (6, 6, 11), (4 * s, 0, 56 - abs(s) * 1.6), AMBER, (0, s * 22, 0)
            )
    return items, height

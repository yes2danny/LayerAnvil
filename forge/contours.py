"""Read pre-separated artwork with one carrier silhouette and planar spot colors."""

import numpy as np

from .shapes import C, color, number


def outlines(data, size):
    """Decode closed XY rings, counterclockwise outside and clockwise inside."""
    extent = number(data["extent"], 1, 10000, "Drawing extent")
    budget = 40000

    def section(rings):
        nonlocal budget
        if not isinstance(rings, list) or not 1 <= len(rings) <= 1000:
            raise ValueError("Expected a list of closed rings.")
        paths = []
        for points in rings:
            if not isinstance(points, list) or not 3 <= len(points) <= budget:
                raise ValueError("Simplify the vector drawing to 40,000 points.")
            budget -= len(points)
            path = np.asarray(points, dtype=float)
            if (
                path.shape != (len(points), 2)
                or not np.isfinite(path).all()
                or np.abs(path).max() > extent * 1.01
            ):
                raise ValueError("Invalid contour coordinates.")
            paths.append(path * (size / extent))
        region = C(paths)
        if region.is_empty():
            raise ValueError("Check the ring winding of the drawing.")
        return region

    art = section(data["outline"])
    x, y, u, v = art.bounds()
    if abs(max(u - x, v - y) - size) > 0.05:
        raise ValueError("Drawing extent must match its longest side.")
    fills = data["fills"]
    if not isinstance(fills, list) or not 1 <= len(fills) <= 5:
        raise ValueError("Choose one to five fills plus the outline.")
    profiles = []
    available = art
    for fill in fills:
        region = section(fill["rings"])
        if (region - available).area() > 0.001:
            raise ValueError(
                "Vector fills must lie inside the outline without overlap."
            )
        region = region ^ available
        profiles.append((region, color(fill["color"])))
        available -= region
    profiles.append((available, color(data["edge"])))
    return art, profiles

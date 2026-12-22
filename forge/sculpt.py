"""Inflate the silhouette of a drawing into a two-sided, freestanding solid."""

import manifold3d as m
import numpy as np

from .flat import rounded
from .shapes import Assembly, M, color, number
from .tracing import ink, raster


def clipped_grid(mask):
    """Clip regular triangles at 50% coverage. Share edge midpoints across faces."""
    h, w = mask.shape
    a = np.arange(w * h).reshape(h, w)[:-1, :-1].ravel()
    faces = np.vstack(
        [np.column_stack(t) for t in [(a, a + 1, a + w + 1), (a, a + w + 1, a + w)]]
    )
    hit = mask.ravel()[faces]
    n = hit.sum(axis=1)
    triangles = [faces[n == 3]]
    # Edges use a canonical integer pair. Only the contour needs new vertices.
    cuts = []
    corners = []
    for count in [1, 2]:
        f = faces[n == count]
        first = np.argmax(hit[n == count] == (count == 1), axis=1)
        i, j, k = np.take_along_axis(f, (first[:, None] + np.arange(3)) % 3, axis=1).T
        corners.append((i, j, k))
        cuts.append(
            np.stack(
                [
                    np.minimum(i, j),
                    np.maximum(i, j),
                    np.minimum(i, k),
                    np.maximum(i, k),
                ],
                axis=1,
            ).reshape(-1, 2)
        )
    edges, ids = np.unique(np.vstack(cuts), axis=0, return_inverse=True)
    mid = ids.reshape(-1, 2) + mask.size
    rim = []
    for count, pair in [(1, mid[: len(cuts[0]) // 2]), (2, mid[len(cuts[0]) // 2 :])]:
        i, j, k = corners[count - 1]
        x, y = pair.T
        if count == 1:
            triangles.append(np.column_stack([i, x, y]))
            rim.append(np.column_stack([x, y]))
        else:
            triangles.extend([np.column_stack([x, j, k]), np.column_stack([k, y, x])])
            rim.append(np.column_stack([y, x]))
    active = np.r_[np.flatnonzero(mask), np.arange(len(edges)) + mask.size]
    index = np.empty(mask.size + len(edges), dtype=np.int64)
    index[active] = np.arange(len(active))
    coords = np.column_stack([active % w, active // w]).astype(float)
    coords[-len(edges) :] = np.column_stack([(edges % w).mean(1), (edges // w).mean(1)])
    return coords, index[np.vstack(triangles)], index[np.vstack(rim)]


def blur(field):
    pad = np.pad(field, 1)
    return (
        pad[1:-1, 2:] + pad[1:-1, :-2] + pad[2:, 1:-1] + pad[:-2, 1:-1] + 4 * field
    ) / 8


def sculpt(p):
    image = raster(p["source"])[::-1]
    mask = ink(image, p["background"], number(p["tolerance"], 0, 190, "Tolerance"))
    if mask.sum() < 25:
        raise ValueError("No silhouette found. Check the background settings.")
    y, x = np.where(mask)
    size = p["size"]
    # Bound resolution independently of source file dimensions.
    pitch = max(np.ptp(x) + 1, np.ptp(y) + 1) / 164
    sample = np.ix_(
        np.arange(y.min(), y.max() + 1, pitch).astype(int),
        np.arange(x.min(), x.max() + 1, pitch).astype(int),
    )
    if min(len(q.ravel()) for q in sample) < 8:
        raise ValueError("Use a wider, connected silhouette.")
    rgb = image[sample][:, :, :3]
    visible = np.pad(mask[sample], 3)
    mask = blur(blur(visible.astype(float))) > 0.42
    # Erode noise. The boundary stays fixed as each relaxation step raises
    # the broad regions further than thin projections such as ears.
    depth = np.zeros_like(mask, dtype=float)
    for _ in range(260):
        depth = mask * (blur(depth) + 1)
    if depth.max() < 5:
        raise ValueError("Use a bold silhouette with more solid areas.")
    depth = np.sqrt(depth / depth.max())
    for _ in range(4):
        depth = blur(depth)
    relief = np.pad(1 - rgb @ np.array([0.299, 0.587, 0.114]) / 255, 3)
    relief = blur(blur(relief * visible)) * mask
    xy, front, rim = clipped_grid(mask)
    if len(xy) > 32000:
        raise ValueError("Simplify the artwork.")
    peak = number(p.get("puff", 38), 10, 80, "Fullness") / 100 * size
    edge = min(1.3, peak / 5)
    radius = np.zeros(len(xy)) + edge
    radius[: mask.sum()] += depth[mask] * (peak / 2 - edge)
    face = radius.copy()
    face[: mask.sum()] += relief[mask] * number(
        p.get("emboss", 1.2), 0, 3, "Detail height"
    )
    # Relax only the contour, leaving an unbroken edge of printable thickness.
    a, b = rim.T
    for _ in range(3):
        smoothed = xy.copy()
        smoothed[a] = 0.6 * xy[a] + 0.2 * xy[b]
        smoothed[b] += 0.2 * xy[a]
        xy = smoothed
    width, height = np.ptp(xy, axis=0)
    scale = (size - 2.5) / height
    if width * scale > 209:
        raise ValueError("This figure is too wide. Reduce its height.")
    xy = (xy - xy.min(0) - [width / 2, 0]) * scale
    n = len(xy)
    points = np.vstack([np.column_stack([xy, face]), np.column_stack([xy, -radius])])
    faces = np.vstack(
        [
            front,
            front[:, ::-1] + n,
            np.column_stack([a, a + n, b + n]),
            np.column_stack([a, b + n, b]),
        ]
    )
    # Smooth across the front/side seam in 3D. Relax the first few rows
    # more than the face to retain eyes and other shallow relief.
    src = faces.reshape(-1)
    dst = faces[:, [1, 2, 0]].reshape(-1)
    degree = np.bincount(src)
    relax = np.full(len(points), 0.025)
    relax[np.r_[a, b, a + n, b + n]] = 0.65
    for _ in range(7):
        np.maximum.at(relax, src, relax[dst] * 0.94)
    for _ in range(36):
        for axis in points.T:
            mean = np.bincount(src, weights=axis[dst]) / degree
            axis += (mean - axis) * relax
    shell = M(m.Mesh(points.astype(np.float32), faces.astype(np.uint32))).simplify(
        0.022
    )
    if shell.is_empty():
        raise ValueError("Simplify the image or change the background mode.")
    parts = shell.decompose()
    body = max(parts, key=lambda q: q.volume())
    if body.volume() < 0.97 * shell.volume():
        raise ValueError("The drawing has separate pieces. Join them or use Standee.")
    # A continuous, low foot leaves 2 mm of interpenetration at the lowest point.
    body = body.rotate((90, 0, 0))
    bounds = body.bounding_box()
    ratio = (size - 2.5) / (bounds[5] - bounds[2])
    body = body.scale((ratio, ratio, ratio))
    bounds = body.bounding_box()
    center = (bounds[0] + bounds[3]) / 2
    body = body.translate((-center, 0, 2.5 - bounds[2]))
    depth = max(18, peak * 0.86, size * 0.38)
    foot = rounded(max(bounds[3] - bounds[0] + 6, 15), depth, 5)
    result = Assembly()
    result.steps = []
    result.add(
        M.extrude(foot, 4.5), color("#243344" if p["border"] == "auto" else p["border"])
    )
    result.add(body, color(p.get("resin", "#e9ac6a")))
    return result

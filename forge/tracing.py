"""Local orthographic rendering, indexed color reduction and contour tracing."""

import base64
import json
import os
from functools import lru_cache

import numpy as np

from . import parallel
from .shapes import C, assemble, number

try:
    from ._layeranvil_mesh import (
        contour_runs,
        front_view,
        ink_mask,
        segment_rgb,
        smooth_ring,
    )
except ImportError:
    contour_runs = front_view = ink_mask = segment_rgb = smooth_ring = None


def native():
    mode = os.getenv("LAYERANVIL_TRACE", "auto")
    if mode == "rust" and ink_mask is None:
        raise RuntimeError(
            "Build the tracing extension with python -m tools.build_native"
        )
    return mode != "python" and ink_mask is not None


def render(items, angle, side=240, tilt=0):
    """Z-buffer the actual CAD faces. Each source color stays unlit."""
    assembly = assemble(items)
    model = assembly.solid.rotate((0, 0, angle)).rotate((tilt, 0, 0))
    if model.is_empty() or model.num_tri() > 200000:
        raise ValueError("Use a non-empty source under 200,000 triangles.")
    raw = model.to_mesh()
    vertices = raw.vert_properties[:, :3].astype(float)
    xy = vertices[:, [0, 2]]
    xy -= xy.min(0)
    width = max(xy.max(0))
    if width < 0.01:
        raise ValueError("Choose a larger source.")
    xy *= (side - 3) / width
    xy += 1
    w, h = np.ceil(xy.max(0)).astype(int) + 2
    # Color and depth use the same triangles and run ordering as the studio.
    paint = np.zeros((len(raw.tri_verts), 3), dtype=np.uint8)
    for i, pid in enumerate(raw.run_original_id):
        a, b = raw.run_index[i : i + 2] // 3
        paint[a:b] = list(bytes.fromhex(assembly.paint.get(int(pid), "#467b9d")[1:]))
    tri = raw.tri_verts
    if native():
        points = np.column_stack((xy, vertices[:, 1])).astype("<f8", copy=False)
        data = front_view(
            points.tobytes(),
            tri.astype("<u4", copy=False).tobytes(),
            paint.tobytes(),
            w,
            h,
        )
        return np.frombuffer(data, np.uint8).reshape(h, w, 4)
    image = np.zeros((h, w, 4), dtype=np.uint8)
    depth = np.full(w * h, np.inf)
    pts = xy[tri]
    low = np.floor(pts.min(1)).astype(int)
    span = np.ceil(pts.max(1)).astype(int) - low + 1
    count = span[:, 0] * span[:, 1]
    if count.sum() > 35000000:
        raise ValueError("Use a simpler model for the front view.")
    end = count.cumsum()
    start = 0
    while start < len(tri):
        stop = min(len(tri), np.searchsorted(end, end[start] + 350000) + 1)
        ids = np.repeat(np.arange(start, stop), count[start:stop])
        offset = (
            np.arange(len(ids))
            + (end[start - 1] if start else 0)
            - end[ids]
            + count[ids]
        )
        x = low[ids, 0] + offset % span[ids, 0]
        y = low[ids, 1] + offset // span[ids, 0]
        a, b, c = pts[ids].transpose(1, 0, 2)
        u, v = b - a, c - a
        dx = x - a[:, 0]
        dy = y - a[:, 1]
        det = u[:, 0] * v[:, 1] - u[:, 1] * v[:, 0]
        valid = det > 1e-8
        det[~valid] = 1
        s = (dx * v[:, 1] - dy * v[:, 0]) / det
        t = (dy * u[:, 0] - dx * u[:, 1]) / det
        valid &= (s >= -1e-7) & (t >= -1e-7) & (s + t <= 1.0000001)
        ids = ids[valid]
        s = s[valid]
        t = t[valid]
        pixels = y[valid] * w + x[valid]
        d = vertices[tri[ids], 1]
        z = (1 - s - t) * d[:, 0] + s * d[:, 1] + t * d[:, 2]
        np.minimum.at(depth, pixels, z)
        close = depth[pixels] == z
        rgba = image.reshape(-1, 4)
        rgba[pixels[close], :3] = paint[ids[close]]
        rgba[pixels[close], 3] = 255
        start = stop
    return image[::-1]


def raster(source):
    w = number(source["cols"], 8, 256, "Image width")
    h = number(source["rows"], 8, 256, "Image height")
    if type(w) != int or type(h) != int or not isinstance(source["rgba"], str):
        raise ValueError("Invalid image.")
    buf = base64.b64decode(source["rgba"], validate=True)
    if len(buf) != 4 * w * h:
        raise ValueError("Invalid image samples.")
    return np.frombuffer(buf, np.uint8).reshape((h, w, 4))


def ink(image, removal, tolerance):
    """Remove only the background connected to the outer edges."""
    if native():
        h, w, _ = image.shape
        mask = ink_mask(image.tobytes(), w, h, removal, tolerance)
        return np.frombuffer(mask, np.bool_).reshape(h, w)
    visible = image[:, :, 3] > 100
    if removal == "alpha" or (removal == "auto" and not visible[[0, -1]].all()):
        return visible
    if removal not in ("auto", "light", "dark"):
        raise ValueError("Choose a background.")
    rgb = image[:, :, :3].astype(float)
    key = {"light": 255, "dark": 0}.get(
        removal, np.median(rgb[[0, -1]][:, [0, -1]], axis=(0, 1))
    )
    allowed = (np.max(np.abs(rgb - key), axis=2) <= tolerance) | ~visible
    flood = np.zeros_like(allowed)
    flood[:, [0, -1]] = True
    flood[[0, -1]] = True
    flood &= allowed
    # Monotone 4-neighbour flood. Preserve enclosed whites such as eye shines.
    for _ in range(sum(visible.shape) * 3):
        old = flood.copy()
        flood[1:] |= old[:-1]
        flood[:-1] |= old[1:]
        flood[:, 1:] |= old[:, :-1]
        flood[:, :-1] |= old[:, 1:]
        flood &= allowed
        if np.array_equal(old, flood):
            break
    return visible & ~flood


def reduce_colors(samples, count, flat=False):
    """Quantize with area-weighted farthest seeds and deterministic Lloyd steps."""
    if native():
        labels, colors = segment_rgb(samples.tobytes(), count, flat)
        indices = np.frombuffer(labels, np.uint8)
        # Keep NumPy's existing ordering for equally common filaments.
        order = np.argsort(-np.bincount(indices, minlength=len(colors) // 3))
        palette = [colors[i : i + 3].hex() for i in range(0, len(colors), 3)]
        return np.argsort(order)[indices], ["#" + palette[j] for j in order]
    rgb = samples.astype(int)
    key = (rgb[:, 0] // 8) * 1024 + (rgb[:, 1] // 8) * 32 + rgb[:, 2] // 8
    _, rev, weights = np.unique(key, return_inverse=True, return_counts=True)
    colors = np.column_stack([np.bincount(rev, weights=c) / weights for c in rgb.T])
    centers = [colors[weights.argmax()]]
    for _ in range(min(count, len(colors)) - 1):
        distances = np.min(np.sum((colors[:, None] - centers) ** 2, axis=2), axis=1)
        centers.append(colors[(distances * weights**0.3).argmax()])
    centers = np.array(centers)
    for _ in range(8):
        nearest = np.sum((colors[:, None] - centers) ** 2, axis=2).argmin(axis=1)
        updated = centers.copy()
        for k in range(len(centers)):
            mask = nearest == k
            if mask.any():
                updated[k] = np.average(colors[mask], weights=weights[mask], axis=0)
        if np.allclose(updated, centers):
            break
        centers = updated
    indices = nearest[rev]
    order = np.argsort(-np.bincount(indices, minlength=len(centers)))
    idx = np.argsort(order)[indices]
    palette = [
        "#{:02x}{:02x}{:02x}".format(*tuple(map(round, c))) for c in centers[order]
    ]
    if flat:
        # Keep a representative source ink for each color cluster. Averaging
        # a dark outline into its neighboring fills makes small spots muddy.
        for j in range(len(palette)):
            colors, freq = np.unique(samples[idx == j], axis=0, return_counts=True)
            if len(freq) and freq.max() >= max(3, 0.04 * freq.sum()):
                palette[j] = "#" + colors[freq.argmax()].tobytes().hex()
    return idx, palette


def rectangles(mask, scale):
    # Collapse runs of pixels into rectangles before a positive-winding union.
    if native():
        h, w = mask.shape
        data = contour_runs(mask.tobytes(), w, h, scale)
        # Manifold accepts writable buffers directly. One contiguous copy
        # avoids a separate conversion for every read-only run rectangle.
        return list(np.frombuffer(data, "<f8").copy().reshape(-1, 4, 2))
    y, x = np.where(
        np.diff(np.pad(mask[::-1].astype(np.int8), ((0, 0), (1, 1))), axis=1)
    )
    if not len(x):
        return []
    if len(x) > 19000:
        raise ValueError("Too many tiny islands. Reduce colors or use simpler art.")
    a = x[::2]
    b = x[1::2]
    r = y[::2]
    rects = np.stack(
        [np.column_stack(v) for v in [(a, r), (b, r), (b, r + 1), (a, r + 1)]], axis=1
    )
    return list(rects.astype(float) * scale)


def _outline_paths(mask, scale, smoothing):
    rects = rectangles(mask, scale)
    if not rects:
        return []
    cross = C(rects)
    if smoothing:
        cross = (
            cross.offset(smoothing, quality=12)
            .offset(-smoothing * 2, quality=12)
            .offset(smoothing, quality=12)
        )
    cross = cross.simplify(max(0.055, scale * 0.46))
    return [p for c in cross.decompose() if c.area() > 0.22 for p in c.to_polygons()]


def outline(mask, scale, smoothing):
    return C(_outline_paths(mask, scale, smoothing))


def _soft_paths(section, pitch):
    """Resample a closed outline and round the stair steps from raster boundaries."""
    paths = []
    use_native = native()
    for path in section.to_polygons():
        z = path[:, 0] + 1j * path[:, 1]
        length = np.abs(np.diff(z, append=z[0]))
        perimeter = length.sum()
        if perimeter < 0.65:
            continue
        sample = np.arange(0, perimeter, min(0.15, pitch * 0.65))
        curve = np.interp(sample, np.r_[0, length.cumsum()], np.r_[z, z[0]])
        if use_native:
            points = smooth_ring(curve.astype("<c16", copy=False).tobytes())
            paths.append(np.frombuffer(points, "<f8").copy().reshape(-1, 2))
            continue
        for _ in range(8):
            curve = (np.roll(curve, 1) + 2 * curve + np.roll(curve, -1)) * 0.25
        paths.append(np.column_stack([curve.real, curve.imag]))
    return paths


def soften(section, pitch):
    return C(_soft_paths(section, pitch)).simplify(0.035)


def _color_paths(mask, scale, smooth, flat):
    # Transfer only arrays. The parent constructs the final CrossSection
    # exactly once, avoiding a second union that could change saved IDs.
    paths = _outline_paths(mask, scale, smooth * 0.56 if flat else smooth)
    if flat:
        return _soft_paths(C(paths), scale)
    return paths


def _regions(field, count, scale, smooth, flat):
    if count > 1 and field.size >= 10000 and native() and parallel.ready():
        jobs = [(field >= i, scale, smooth, flat) for i in range(count)]
        for paths in parallel.ordered(_color_paths, jobs):
            section = C(paths)
            yield section.simplify(0.035) if flat else section
    else:
        for i in range(count):
            section = outline(field >= i, scale, smooth * 0.56 if flat else smooth)
            yield soften(section, scale) if flat else section


@lru_cache(maxsize=8)
def trace(key, angle, removal, tolerance, count, size, smooth, tilt=0, flat=False):
    source = json.loads(key)
    if source["kind"] == "builder":
        image = render(source["settings"]["items"], angle, tilt=tilt)
        removal = "alpha"
    elif source["kind"] == "art":
        image = raster(source)
    else:
        raise ValueError("Use artwork or a 3D shape project.")
    mask = ink(image, removal, tolerance)
    if mask.sum() < 25:
        raise ValueError("No silhouette found. Check background mode and tolerance.")
    y, x = np.where(mask)
    sl = np.s_[y.min() : y.max() + 1, x.min() : x.max() + 1]
    image = image[sl]
    mask = mask[sl]
    idx, palette = reduce_colors(image[:, :, :3][mask], count, flat)
    if flat:
        # Trace the dark linework last to retain thin strokes.
        dark = min(
            range(len(palette)), key=lambda j: sum(bytes.fromhex(palette[j][1:]))
        )
        order = [j for j in range(len(palette)) if j != dark] + [dark]
        idx = np.argsort(order)[idx]
        palette = [palette[j] for j in order]
    field = np.full(mask.shape, -1)
    field[mask] = idx
    scale = size / max(mask.shape)
    slices = []
    regions = _regions(field, len(palette), scale, smooth, flat)
    for paint, region in zip(palette, regions, strict=True):
        if slices:
            region = region ^ slices[-1][0]
        if region.is_empty() or region.area() < 0.5:
            break
        slices.append((region, paint))
    if not slices:
        raise ValueError(
            "Increase scale or reduce smoothing to retain visible features."
        )
    return slices

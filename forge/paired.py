"""Use a full, colored triangle surface alongside flat source artwork."""

import base64

import manifold3d as m
import numpy as np

from .shapes import Assembly, C, M, color


def decode(data):
    """Read bounded, little-endian, indexed arrays. Positions have unit height."""

    def array(key, dtype):
        encoded = data[key]
        if not isinstance(encoded, str) or len(encoded) > 2_600_000:
            raise ValueError("Invalid surface data.")
        return np.frombuffer(
            base64.b64decode(encoded, validate=True), dtype=dtype
        ).reshape(-1, 3)

    v = array("points", "<f4")
    f = array("triangles", "<u4")
    rgb = array("rgb", "u1")
    if (
        not 4 <= len(f) <= 160000
        or not 4 <= len(v) <= 100000
        or v.shape != rgb.shape
        or f.max() >= len(v)
        or not np.isfinite(v).all()
        or np.abs(v).max() > 5
        or abs(v[:, 2].min()) > 0.0001
        or abs(v[:, 2].max() - 1) > 0.0001
    ):
        raise ValueError(
            "Invalid indexed surface. Check positions, triangles and colors."
        )
    # Leave the normal property channels free. The +1 sentinel separates
    # true black from unpainted surfaces like the added base.
    props = np.column_stack([v, np.zeros_like(v), rgb.astype(np.float32) + 1])
    body = M(m.Mesh(props, f.copy()))
    if body.is_empty() or body.status() != m.Error.NoError or body.volume() <= 0:
        raise ValueError("The figure needs a closed, oriented surface.")
    return body, v


def paired_figure(p):
    body, v = decode(p["source"]["surface"])
    height = p["size"]
    base = min(4.8, max(2.4, height * 0.056))
    inset = min(base * 0.56, height * 0.032)
    scale = height - base + inset
    # Give the lowest points a common landing surface and keep the model
    # center over the foot even for silhouettes with a long projecting tail.
    toe = v[v[:, 2] < 0.095, :2] * scale
    foot = C.circle(max(5, scale * 0.18), 72)
    for point in (
        toe[toe[:, 0].argmin()],
        toe[toe[:, 0].argmax()],
        toe[toe[:, 1].argmin()],
        toe[toe[:, 1].argmax()],
    ):
        foot += C.circle(max(3, scale * 0.07), 40).translate(tuple(point))
    foot = (foot + C.hull_points(toe)).hull().offset(1.6, quality=48)
    rim = color("#26374a" if p["border"] == "auto" else p["border"])
    result = Assembly()
    result.steps = []
    result.add(M.extrude(foot, base * 0.75), rim)
    result.add(
        M.extrude(foot.offset(-0.62), base * 0.29).translate((0, 0, base * 0.71)),
        "#598f94",
    )
    result.add(body.scale((scale,) * 3).translate((0, 0, base - inset)), "#b6bcc3")
    result.solid = result.solid.rotate((0, 0, p["angle"]))
    result.painted = True
    return result

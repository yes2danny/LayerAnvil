"""Geometry-aware Bambu object settings. The slicer still places the trees."""

import base64
from dataclasses import dataclass
from functools import lru_cache

import numpy as np

# First-pass thresholds in mm, relative to the upright, bed-aligned model.
# These only select reinforcement. They never filter a candidate contact.
HIGH = 60.0
REACH = 6.0
THICKER = "3"
DENSE_SPACING = "0.25"
LONG_ANGLE = "40"
# Eight axes, both signs, to estimate the footprint even on diagonal features.
_angles = np.arange(8) * np.pi / 8
_AXES = np.stack((np.cos(_angles), np.sin(_angles)))
_STL = np.dtype([("normal", "<3f4"), ("points", "<f4", (3, 3)), ("tag", "<u2")])


@dataclass(frozen=True)
class Survey:
    height: float
    reach: float | None
    count: int
    mask: str

    @property
    def reinforce(self):
        return self.count > 0 and (
            self.height >= HIGH or self.reach is None or self.reach >= REACH
        )

    def describe(self):
        if not self.count:
            return "No downward faces above the bed. Automatic trees stay enabled."
        if not self.reinforce:
            return "Standard trees. Small overhangs included."
        reasons = []
        if self.height >= HIGH:
            reasons.append(f"undersides up to {self.height:.1f} mm high")
        if self.reach is None:
            reasons.append("no flat base detected")
        elif self.reach >= REACH:
            reasons.append(f"{self.reach:.1f} mm beyond the base")
        return (
            f"Reinforced trees ({THICKER} mm) for {' and '.join(reasons)}. "
            "Denser contact layers. Small overhangs included."
        )


def enabled(project):
    settings = project["settings"]
    if project["kind"] == "creature":
        return settings.get("treeSupports") is not False
    return project["kind"] == "builder" and settings.get("adaptiveSupports") is True


def extent(points):
    # Bound temporary memory, including for large imported meshes.
    upper = np.full(len(_angles), -np.inf)
    lower = -upper
    for i in range(0, len(points), 16384):
        projection = points[i : i + 16384, :2] @ _AXES
        upper = np.maximum(upper, projection.max(axis=0))
        lower = np.minimum(lower, projection.min(axis=0))
    return np.concatenate([upper, -lower])


@lru_cache(maxsize=3)
def survey(stl):
    # Only called with our checked binary export. Use the exact face order of
    # the viewer, including triangles sharing a vertex with the build plate.
    triangles = np.frombuffer(stl, dtype=_STL, offset=84)["points"].astype(float)
    a, b, c = triangles.transpose(1, 0, 2)
    ab = b[:, :2] - a[:, :2]
    ac = c[:, :2] - a[:, :2]
    down = ab[:, 0] * ac[:, 1] < ab[:, 1] * ac[:, 0]
    z = triangles[:, :, 2]
    on_bed = z.max(axis=1) == z.min()
    include = down & ~on_bed
    count = int(include.sum())
    height = reach = 0.0
    if count:
        points = triangles[include].reshape(-1, 3)
        height = float(points[:, 2].max() - z.min())
        bed = triangles[on_bed & down].reshape(-1, 3)
        reach = (
            max(0.0, float((extent(points) - extent(bed)).max())) if len(bed) else None
        )
    mask = base64.b64encode(np.packbits(include, bitorder="little")).decode()
    return Survey(height, reach, count, mask)


def plate_settings(project, stl):
    if not enabled(project):
        return None
    options = {
        "enable_support": "1",
        "support_type": "tree(auto)",
        "support_remove_small_overhang": "0",
        "support_critical_regions_only": "0",
        "support_on_build_plate_only": "0",
        "bridge_no_support": "0",
    }
    scan = survey(stl)
    if scan.reinforce:
        options["tree_support_branch_diameter"] = THICKER
        options["support_interface_spacing"] = DENSE_SPACING
    if scan.reach is not None and scan.reach >= REACH:
        options["support_threshold_angle"] = LONG_ANGLE
    settings = project["settings"]
    # Avoid skipped layers at the tip, including after conversion to shapes.
    if (project["kind"] == "creature" and settings.get("accessory") == "horn") or (
        project["kind"] == "builder" and settings.get("classicWalls") is True
    ):
        options["wall_generator"] = "classic"
    return options

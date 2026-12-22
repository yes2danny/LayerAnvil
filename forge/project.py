"""A portable project contains inputs, never local paths or generated triangles."""

import json
from dataclasses import asdict, dataclass
from hashlib import sha256

from .lettering import GLYPHS
from .maze import LEVELS, generate, validate_route

SIZES = (54, 66, 84)
FINISHES = ("orbit", "solar", "plain")


@dataclass(frozen=True)
class Project:
    seed: int = 847291
    level: str = "classic"
    gap: float = 0.35
    diameter: int = 66
    finish: str = "orbit"
    initials: str = ""
    route: tuple | None = None
    version: int = 1

    def __post_init__(self):
        if type(self.version) is not int or self.version != 1:
            raise ValueError("Unsupported project version.")
        if type(self.seed) is not int or not 0 <= self.seed <= 999999999:
            raise ValueError("Choose a seed between 0 and 999999999.")
        if type(self.level) is not str or self.level not in LEVELS:
            raise ValueError("Unknown level.")
        if type(self.gap) not in (float, int) or not 0.25 <= self.gap <= 0.55:
            raise ValueError("Use a radial gap of 0.25–0.55 mm.")
        if (
            type(self.diameter) is not int
            or self.diameter not in SIZES
            or self.finish not in FINISHES
        ):
            raise ValueError("Unsupported size or finish.")
        if (
            not isinstance(self.initials, str)
            or len(self.initials) > 3
            or any(c not in GLYPHS for c in self.initials)
        ):
            raise ValueError("Use up to three letters A–Z or digits.")
        if self.route is not None:
            cells = validate_route(self.route, LEVELS[self.level][0])
            object.__setattr__(self, "route", tuple(cells))

    @classmethod
    def load(cls, data):
        if (
            not isinstance(data, dict)
            or not {"seed", "level", "gap"} <= data.keys()
            or data.keys() - cls.__dataclass_fields__.keys()
        ):
            raise ValueError("Choose an OpenForge project JSON file.")
        return cls(**data)

    def maze(self):
        return generate(self.seed, self.level, self.route)

    def json(self):
        return json.dumps(asdict(self), sort_keys=True, indent=2) + "\n"

    @property
    def code(self):
        return sha256(self.json().encode()).hexdigest()[:8].upper()

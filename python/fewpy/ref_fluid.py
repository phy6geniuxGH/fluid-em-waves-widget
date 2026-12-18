"""NumPy reference for testing the Rust fluid solver. Unit cell spacing.

Arrays use [y, x] from the lower left. Store west and south face velocities
per cell. The missing east and north wall faces are zero or periodic copies.
Obstacle geometry is fixed at construction. Arithmetic is float64 throughout.
"""

import numpy as np
from numpy.typing import NDArray

Field = NDArray[np.float64]
Mask = NDArray[np.bool_]
SWEEPS = 100
MAX_RADIUS = 32
MAX_SPEED = 4.0  # Assumed brush limit until the interactive brush lands.
MAX_DYE = 1.0


class Fluid:
    def __init__(
        self,
        width: int,
        height: int,
        *,
        solid: Mask | None = None,
        periodic: bool = False,
        dt: float = 0.1,
        strength: float = 0.0,
    ) -> None:
        if not (1 <= width <= 2048 and 1 <= height <= 2048):
            raise ValueError("grid dimensions must each be in 1..2048")
        if periodic and (width % 2 or height % 2):
            raise ValueError("periodic red-black grids need even dimensions")
        if not np.isfinite(dt) or dt <= 0 or not np.isfinite(strength):
            raise ValueError("invalid time step or confinement strength")
        self.width, self.height = width, height
        self.periodic, self.dt, self.strength = periodic, dt, strength
        shape = (height, width)
        self.y, self.x = np.indices(shape, dtype=np.float64)
        self.u, self.v, self.dye, self.q = (np.zeros(shape) for _ in range(4))
        self.solid = np.zeros(shape, dtype=bool) if solid is None else np.array(solid, dtype=bool)
        if self.solid.shape != shape:
            raise ValueError("solid mask must match the grid")
        self.solid.flags.writeable = False
        self._obstacles = bool(self.solid.any())
        fluid = ~self.solid
        self.west = fluid & np.roll(fluid, 1, axis=1)
        self.south = fluid & np.roll(fluid, 1, axis=0)
        if not periodic:
            self.west[:, 0] = False
            self.south[0, :] = False
        east = np.roll(self.west, -1, axis=1)
        north = np.roll(self.south, -1, axis=0)
        degree = self.west.astype(float) + self.south + east + north
        # A sentinel at the end of the pressure array supplies zero on blocked faces.
        index = np.arange(width * height).reshape(shape)
        neighbors = [
            np.where(valid, np.roll(index, shift, axis=axis), index.size)
            for valid, shift, axis in [
                (self.west, 1, 1),
                (east, -1, 1),
                (self.south, 1, 0),
                (north, -1, 0),
            ]
        ]
        self._colors = []
        for color in (0, 1):
            use = ((self.x + self.y) % 2 == color) & (degree > 0)
            self._colors.append((index[use], 1.0 / degree[use], *(a[use] for a in neighbors)))

    def clamp_faces(self) -> None:
        self.u[~self.west] = 0.0
        self.v[~self.south] = 0.0

    def divergence(self) -> Field:
        return (np.roll(self.u, -1, 1) - self.u) + (np.roll(self.v, -1, 0) - self.v)

    def project(self, sweeps: int = SWEEPS) -> None:
        """Solve for pressure impulse from zero with red then black updates."""
        self.clamp_faces()
        rhs = self.divergence().ravel()
        p = np.zeros(rhs.size + 1)
        for _ in range(sweeps):
            for cells, inv, w, e, s, n in self._colors:
                p[cells] = ((p[w] + p[e]) + (p[s] + p[n]) - rhs[cells]) * inv
        self.q[:] = p[:-1].reshape(self.q.shape)
        self.u -= self.q - np.roll(self.q, 1, 1)
        self.v -= self.q - np.roll(self.q, 1, 0)
        self.clamp_faces()

    def _sample(self, field: Field, x: Field, y: Field, *, dye: bool = False) -> Field:
        """Bilinear interpolation in sample-index space, excluding solid dye donors."""
        if not self.periodic:
            x = x.clip(0, self.width - (0 if field is self.u else 1))
            y = y.clip(0, self.height - (0 if field is self.v else 1))
        left, bottom = np.floor(x).astype(int), np.floor(y).astype(int)
        a, b = x - left, y - bottom
        left %= self.width
        bottom %= self.height
        right, top = (left + 1) % self.width, (bottom + 1) % self.height
        if not dye or not self._obstacles:
            low = field[bottom, left] * (1 - a) + field[bottom, right] * a
            high = field[top, left] * (1 - a) + field[top, right] * a
            return low * (1 - b) + high * b
        result, weight = np.zeros_like(x), np.zeros_like(x)
        for i, wx in ((left, 1 - a), (right, a)):
            for j, wy in ((bottom, 1 - b), (top, b)):
                w = wx * wy * ~self.solid[j, i]
                weight += w
                result += field[j, i] * w
        return np.divide(result, weight, out=result, where=weight > 0)

    def _clip(self, x: Field, y: Field, dx: Field, dy: Field) -> tuple[Field, Field]:
        """Traverse grid crossings in order and stop at the first solid cell."""
        if not self._obstacles:
            return x + dx, y + dy
        i, j = x.astype(int), y.astype(int)
        sx, sy = np.sign(dx).astype(int), np.sign(dy).astype(int)
        stop = np.ones_like(dx)
        while True:
            tx = np.divide(i + (sx > 0) - x, dx, out=np.full_like(x, np.inf), where=dx != 0)
            ty = np.divide(j + (sy > 0) - y, dy, out=np.full_like(y, np.inf), where=dy != 0)
            t = np.minimum(tx, ty)
            cross = t < stop
            if not cross.any():
                break
            i += sx * (cross & (tx <= ty))
            j += sy * (cross & (ty <= tx))
            if self.periodic:
                blocked = self.solid[j % self.height, i % self.width]
            else:
                blocked = self.solid[j.clip(0, self.height - 1), i.clip(0, self.width - 1)]
            hit = cross & blocked
            stop[hit] = t[hit]
        return x + dx * stop, y + dy * stop

    def _advect(self, field: Field, ox: float, oy: float) -> Field:
        x, y = self.x + ox, self.y + oy
        u = self._sample(self.u, x, y - 0.5)
        v = self._sample(self.v, x - 0.5, y)
        mx, my = self._clip(x, y, -0.5 * self.dt * u, -0.5 * self.dt * v)
        dx = -self.dt * self._sample(self.u, mx, my - 0.5)
        dy = -self.dt * self._sample(self.v, mx - 0.5, my)
        x, y = self._clip(x, y, dx, dy)
        return self._sample(field, x - ox, y - oy, dye=field is self.dye)

    def advect_velocity(self) -> None:
        self.clamp_faces()
        self.u, self.v = self._advect(self.u, 0, 0.5), self._advect(self.v, 0.5, 0)
        self.clamp_faces()

    def advect_dye(self) -> None:
        self.dye = self._advect(self.dye, 0.5, 0.5)
        self.dye[self.solid] = 0.0

    def confine(self) -> None:
        if not self.strength:
            return
        # Curl at vertices, then average each force component to its face.
        curl = self.v - np.roll(self.v, 1, 1) - self.u + np.roll(self.u, 1, 0)
        if not self.periodic:
            curl[0, :] = curl[:, 0] = 0
        mag = np.abs(curl)
        dx = (np.roll(mag, -1, 1) - np.roll(mag, 1, 1)) * 0.5
        dy = (np.roll(mag, -1, 0) - np.roll(mag, 1, 0)) * 0.5
        norm = np.hypot(dx, dy)
        scale = np.divide(
            self.dt * self.strength * curl, norm, out=np.zeros_like(curl), where=norm > 1e-6
        )
        fx, fy = dy * scale, -dx * scale
        self.u += 0.5 * (fx + np.roll(fx, -1, 0))
        self.v += 0.5 * (fy + np.roll(fy, -1, 1))
        self.clamp_faces()

    def brush(self, x: int, y: int, vx: float, vy: float, radius: int, dye: float) -> None:
        """Stamp a bounded velocity and dye disk around cell (x,y)."""
        r = min(MAX_RADIUS, max(2, radius))
        scale = MAX_SPEED / max(MAX_SPEED, np.hypot(vx, vy))
        dx, dy = self.x - x, self.y - y
        self.u[(dx - 0.5) ** 2 + dy**2 <= r * r] = vx * scale
        self.v[dx**2 + (dy - 0.5) ** 2 <= r * r] = vy * scale
        self.dye[(dx**2 + dy**2 <= r * r) & ~self.solid] = np.clip(dye, 0, MAX_DYE)
        self.clamp_faces()

    def step(self) -> None:
        self.advect_velocity()
        self.confine()
        self.project()
        self.advect_dye()

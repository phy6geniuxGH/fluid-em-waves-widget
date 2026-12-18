"""NumPy test reference for transverse magnetic finite-difference time-domain waves.

Unit spacing, bottom row first. Ez lives at (x,y), Hx at (x,y+1/2) and
Hy at (x+1/2,y). An absorbing axis has a graded split-field perfectly
matched layer and conducting end planes. Other axes are periodic.
"""

from dataclasses import dataclass

import numpy as np
from numpy.typing import NDArray

Field = NDArray[np.float64]
LAYER = 24


def _material(value: float | Field, shape: tuple[int, int]) -> Field:
    data = np.asarray(value, dtype=np.float64)
    if data.ndim and data.shape != shape:
        raise ValueError("material shape must match the grid")
    if not np.all(np.isfinite(data) & (data > 0)):
        raise ValueError("material coefficients must be positive and finite")
    return data


@dataclass(frozen=True)
class _Loss:
    decay: Field
    gain: Field


def _loss(size: int, offset: float, dt: float, speed: float, absorb: bool) -> _Loss:
    x = np.arange(size) + offset
    depth = np.clip(1 - np.minimum(x, size - 1 - x) / LAYER, 0, 1)
    rate = -2 * speed * np.log(1e-6) * depth**3 / LAYER if absorb else np.zeros(size)
    half = rate * dt / 2
    return _Loss((1 - half) / (1 + half), dt / (1 + half))


@dataclass(frozen=True)
class Source:
    """Soft electric source on a point or line. Times and periods are in steps."""

    x: int | slice
    y: int | slice
    period: float
    amplitude: float = 1.0
    phase: float = 0.0
    ramp: int = 0
    center: float = 0.0
    width: float | None = None

    def __post_init__(self) -> None:
        if not np.isfinite([self.period, self.amplitude, self.phase, self.center]).all():
            raise ValueError("nonfinite source parameter")
        if self.period <= 0 or self.ramp < 0:
            raise ValueError("expected positive period and nonnegative ramp")
        if self.width is not None and (not np.isfinite(self.width) or self.width <= 0):
            raise ValueError("expected positive finite Gaussian width")

    def value(self, step: int) -> float:
        t = step - self.center
        envelope = min(step / self.ramp, 1.0) if self.ramp else 1.0
        if self.width is not None:
            envelope *= np.exp(-((t / self.width) ** 2))
        return self.amplitude * envelope * np.sin(2 * np.pi * t / self.period + self.phase)


class Fdtd:
    """Advance magnetic half steps before electric full steps. Use set_ez to initialize."""

    def __init__(
        self,
        width: int,
        height: int,
        *,
        dt: float = 0.5,
        eps: float | Field = 1.0,
        mu: float = 1.0,
        absorb_x: bool = False,
        absorb_y: bool = False,
        pec: NDArray[np.bool_] | None = None,
    ) -> None:
        if not (1 <= width <= 2048 and 1 <= height <= 2048):
            raise ValueError("invalid grid dimensions")
        if (absorb_x and width <= 2 * LAYER) or (absorb_y and height <= 2 * LAYER):
            raise ValueError("absorbing layers leave no interior")
        shape = (height, width)
        permittivity = _material(eps, shape)
        if not np.isfinite(mu) or mu <= 0:
            raise ValueError("permeability must be positive and finite")
        fastest = 1.0 / np.sqrt(permittivity.min() * mu)
        if not np.isfinite(dt) or dt <= 0 or fastest * dt > 1 / np.sqrt(2):
            raise ValueError("time step violates the Courant limit")
        if pec is not None and pec.shape != shape:
            raise ValueError("conductor shape must match the grid")
        self.dt, self.mu, self.tick = dt, mu, 0
        self.eps = np.broadcast_to(permittivity, shape).copy()
        self.pec = np.zeros(shape, dtype=bool) if pec is None else np.array(pec, dtype=bool)
        if absorb_x:
            self.pec[:, [0, -1]] = True
        if absorb_y:
            self.pec[[0, -1], :] = True
        exterior = 1 / np.sqrt(self.eps[0, 0] * mu)
        self._ex = _loss(width, 0.0, dt, exterior, absorb_x)
        self._ey = _loss(height, 0.0, dt, exterior, absorb_y)
        self._hx = _loss(height, 0.5, dt, exterior, absorb_y)
        self._hy = _loss(width, 0.5, dt, exterior, absorb_x)
        self.ez, self.hx, self.hy, self.ezx, self.ezy = (np.zeros(shape) for _ in range(5))

    def set_ez(self, electric: Field) -> None:
        if electric.shape != self.ez.shape or not np.isfinite(electric).all():
            raise ValueError("invalid initial electric field")
        self.ez[:] = electric
        self.ez[self.pec] = 0
        self.ezx[:] = self.ezy[:] = 0.5 * self.ez

    def advance_h(self) -> None:
        """Forward differences. Wrap is inactive across the two zero end planes."""
        self.hx *= self._hx.decay[:, None]
        self.hx -= self._hx.gain[:, None] * (np.roll(self.ez, -1, 0) - self.ez) / self.mu
        self.hy *= self._hy.decay
        self.hy += self._hy.gain * (np.roll(self.ez, -1, 1) - self.ez) / self.mu

    def advance_e(self, sources: tuple[Source, ...] = ()) -> None:
        """Backward differences followed by soft injection and conductor enforcement."""
        self.ezx *= self._ex.decay
        self.ezx += self._ex.gain * (self.hy - np.roll(self.hy, 1, 1)) / self.eps
        self.ezy *= self._ey.decay[:, None]
        self.ezy -= self._ey.gain[:, None] * (self.hx - np.roll(self.hx, 1, 0)) / self.eps
        for source in sources:
            half = source.value(self.tick) * 0.5
            self.ezx[source.y, source.x] += half
            self.ezy[source.y, source.x] += half
        self.ezx[self.pec] = self.ezy[self.pec] = 0
        np.add(self.ezx, self.ezy, out=self.ez)
        self.tick += 1

    def step(self, sources: tuple[Source, ...] = ()) -> None:
        self.advance_h()
        self.advance_e(sources)

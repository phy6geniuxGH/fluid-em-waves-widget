# Physics test map

Phase 1 design. All fixture values and solver choices are proposed assumptions.
All pass limits and time budgets are targets. The production solver is unmeasured.
Use this map to implement independent NumPy references first, then the Rust kernels.

## Common contract

- Grids are width x height in cells, origin at the lower left, spacing h = 1.
  Coordinates are zero based. Time step is dt. Start from zero unless specified.
  All fixtures are analytic and seedless except the brush and replay cases.
- Rust stores fields and advances in 32-bit floating point (f32). Compute configuration
  limits, reference fields and diagnostics in 64-bit floating point (f64). Accumulate
  diagnostics in row order. Fail on nonfinite inputs or results before comparisons.
- Budgets are seconds per complete case on a Ryzen 9 7945HX, optimized Cargo test
  profile or pytest with a release extension, excluding build and collection. Report
  overruns separately from physics failures. Print commit, profile, executable or
  `fewpy.core_path()`, thread count, measured values and worst location or step.
- `cargo test` runs Rust directly. `pytest` drives the Rust extension for physics
  and compares independent implementations for parity. Run all cases before merge.

## Stable Fluids

Use a staggered marker-and-cell grid. Pressure and dye live at centers, normal
velocities on faces in cells per time unit. Default dt = 0.1, zero viscosity,
free-slip closed walls and no forcing. Advect with a semi-Lagrangian midpoint
backtrace and bilinear sampling. Clip paths at the first solid face and renormalize
valid donor weights. Apply brush, advect velocity, add confinement, project, then
advect dye with the corrected velocity.

Use face differences D for divergence and the matching gradient G. Solve
`D G q = D u` for the pressure impulse q, then subtract G q. Clamp solid flux
before and after the solve, omit blocked neighbors and skip isolated cells.
Start q at zero. Prefer 100 red-black Gauss-Seidel sweeps (red then black) over
Jacobi for immediate reuse of corrected neighbors and one pressure buffer.
Synchronize colors. PT-F04 fixes the production count for the medium grid.
PT-P02 uses a shorter solve to isolate implementation parity.

Confinement adds `dt * strength * h * (N cross curl(u))`, interpolated to faces,
where N is the unit gradient of curl magnitude, zero below gradient norm 1e-6.
Use strength 0.2 in PT-F02 and PT-F04 and zero elsewhere to isolate transport.

| Test | Fixture and measurement | Pass target and reason | Runner / seconds |
|---|---|---|---|
| PT-F01 projection | 64x64 periodic. Set x-face velocity to sin(pi*x/4), y-face velocity to zero. Project once. Compute root mean square of D u over all cells before and after. | Initial value above 0.5 and final <= 1e-3 per time unit. This removes over 99.8% of a resolved compressive mode and catches a missing correction. | cargo test / 0.1 |
| PT-F02 stress | 32x32 closed. Every step for 10,000 steps inject maximum allowed brush speed, radius and dye. Use unsigned 32-bit state initially 42, advance by (1664525 * state + 1013904223) modulo 2^32 per coordinate, use top five bits for x then y. Cycle directions east, north, west, south. | Scan every velocity, dye and pressure value each step. Zero nonfinite values, including transient failures. Log resolved brush limits. | cargo test / 12 |
| PT-F03 obstacle | 64x48 closed. Solid column x=32 spans full height. Initially dye=1 at x<32. Drive faces at x=30,31 toward the wall at speed 2 before each of 100 steps. | Every blocked normal face exactly zero after each projection, maximum absolute dye at x>32 <= 1e-6 throughout. Explicit clamps are exact and the initially empty side has no donor. | cargo test / 0.5 |

### PT-F04 production projection | cargo test | 1 second

Use 256x256 closed walls and the wake cylinder centered at index (64,128),
radius rounded up from 0.06 times grid width to 16 cells. Block cells within
or on that circle. Set west and south face speeds to sin(pi*x/16) and
sin(pi*y/16) using integer face indices. Add one rightward brush dab to
west faces, `2*exp(-((x-104)^2+(y-127.5)^2)/128)`. Use the same Gaussian
with unit amplitude centered at (103.5,127.5) for dye. Clamp blocked faces.
Run one complete step from this fixed input, including confinement, then
repeat with four workers. This isolates a single solve from accumulated decay.

Record root mean square and peak absolute divergence over fluid cells immediately
before and after 100 sweeps and velocity correction. Require initial root mean
square in [0.19,0.21] and initial peak in [1.30,1.40]. Require final root mean
square <= 0.042 and <= 0.21 times initial, peak <= 0.20 and <= 0.15 times
initial, all absolute values per time unit. Assert the medium default is 100.
These limits allow modest boundary interpolation differences around the
calibration ratios of 0.205 and 0.141 from the throwaway b0002 spike.
See the local spike report for build and timings. Keep PT-F01 as the separate
short-wave accuracy gate. This fixture cannot certify all wavelengths.

## Electromagnetic waves

Use finite-difference time-domain (FDTD) transverse magnetic polarization along z
(TMz). On a Yee grid, electric Ez is at integer positions and times, magnetic
Hx at y half offsets and Hy at x half offsets, both at half times. Advance H
by the negative curl of E, then E by the curl of H, then add the source.
Normalize vacuum permittivity eps and permeability mu to 1. Default vacuum,
dt = 0.5, no source. Require positive finite material coefficients and
`S = max(1/sqrt(eps*mu)) * dt/h <= 1/sqrt(2)` for square cells.

Prefer graded split-field perfectly matched layers (PML) for the first uniform
exterior. Split Ez into x and y contributions and damp each directional derivative
pair with matched electric and magnetic loss rates. This keeps the update local
and avoids convolution history. Consider convolutional PML if grazing incidence
or broadband tests expose unacceptable returns. Use 24 cells inside each absorbing
edge, terminated by a perfect electric conductor (PEC), with tangential E zero.
At staggered depth fraction r use rate `a = -4*c*ln(1e-6)*r^3/(2*24*h)`
for exterior speed c. For signed curl term b including material scaling use
`new = ((1-a*dt/2)*old + dt*b)/(1+a*dt/2)`. Corners use both rates.
The continuous round-trip design amplitude is an assumption. PT-E02 sets the gate.

**Exterior-permittivity rule:** derive all PML electric and magnetic loss rates once from
the exterior medium at `(0, 0)`, using `c = 1/sqrt(eps[0,0] * mu)`. The exterior rim stays
uniform vacuum for built-in presets and paint commands; heterogeneous interior cells affect
the local electric update and Courant limit, not the PML profile. This keeps the matched
layer independent of material pixels inside the domain; PT-P04 and PT-E06 cover a varied
interior with the exterior held at vacuum.

### PT-E01 phase speed | pytest | 2 seconds

256x8 periodic, uniform (eps, mu) = (1,1), (4,1) and (1,2). Initialize Ez as
cos(2*pi*x/32), H zero. Track the signed cosine coefficient each step through
eight predicted periods. Linearly interpolate downward zero crossings and average
successive intervals to get period T. Require at least six intervals and
`abs((32/T)*sqrt(eps*mu)-1) <= 0.02` for each material. This measures phase
speed at a resolved wavelength without timing a dispersive pulse front.

### PT-E02 reflection | pytest | 2 seconds

320x8, periodic y, absorbing x. Add a uniform Ez line at x=80 with
`exp(-((n-100)/24)^2)*sin(2*pi*(n-100)/48)` at step n. Record row-mean Ez
at x=160 through step 920. Repeat on 640x8 with just the right edge moved.
Use peak absolute reference signal over steps 180 to 340 as incident amplitude A.
Use peak absolute difference over steps 720 to 920 as return B. The near layer
starts at x=296, so the expected first return peaks near step 804.
Require A > 1e-3 and `20*log10(B/A) < -40` decibels (zero return passes).
This caps reflected amplitude below 1% at normal incidence. The paired domain
removes the common left return and pulse tail.

### PT-E03 source-free energy | cargo test | 1 second

96x96 periodic vacuum. Start Ez as a centered Gaussian of standard deviation
6 cells and unit peak, H zero. For 2,000 steps evaluate the discrete invariant
`U[n] = h^2/2 * sum(eps*Ez[n]^2 + mu*H[n-1/2] dot H[n+1/2])`
using both magnetic components before and after the H update. Require positive
initial energy and `abs(U[n]/U[0]-1) <= 1e-4` at every step. This bounds drift
in either direction against a fixed baseline while allowing f32 roundoff.
The cross-time product cancels leapfrog staggering. A same-index sum of squares
can oscillate. This lossless check excludes absorbing layers.

### PT-E04 Courant validation | cargo test | 0.1 seconds

32x32 periodic, no source. For vacuum and a vacuum grid with one eps=0.25 cell,
compute the limiting dt in f64 from the fastest cell. Accept the limit and
0.99 times it, reject 1.001 times it, zero, negative and nonfinite dt during
configuration. Require every outcome before allocation or stepping to prevent
unstable states and catch use of an average speed.

### PT-E05 double slit | pytest | 15 seconds

Budget applies to the Rust extension. Mark the independent NumPy version
as slow and run it explicitly for reference acceptance.
768x512 vacuum with absorbing edges. PEC row y=80 except two five-cell openings
centered at x=336 and 432. Drive Ez across the interior at y=48 with a sine of
period 24 steps (wavelength 12), ramp linearly over eight periods. After 1,440
steps average Ez squared for 20 periods on y=464. Find the central peak within
12 cells of x=384 and the strongest local maximum on each side at offsets
32 to 64. Refine positions by three-point parabolic interpolation. Require
distinct peaks with an intervening minimum below half the weaker peak on each side.
Both adjacent spacings must be within 5% of `wavelength * distance / separation
= 12 * 384 / 96 = 48` cells. The first pair limits angular error and the
multi-period average suppresses phase dependence.

### PT-E06 heterogeneous decay | cargo test | 5 seconds

128x128 with 24-cell PML on every side. Use an eps=4 disk of radius 10 at
(74,64) and a PEC bar x=88..90, y=44..84 inclusive. Initialize Ez as a
unit Gaussian centered at (48,64), standard deviation 5, truncated outside
radius 20. Split equally, set both magnetic components to zero and disable
all sources for 3,000 steps. Require zero tangential electric field at the
bar and rim. Include the layer and local material weights in PT-E03's U.

Check non-growth with explicit layer work. For the step n to n+1, let Ebar
and Ebar_j be adjacent-time averages of total and directional split Ez.
For each magnetic component let Hmid = H[n+1/2] and Hbar =
(H[n-1/2] + 2 Hmid + H[n+3/2])/4. Compute signed work independently using
the specified staggered rates, zero outside the layer:

```text
W[n] = dt*h^2 * sum(eps*Ebar*(a_x*Ebar_x + a_y*Ebar_y)
                     + mu*(a_y*Hxmid*Hxbar + a_x*Hymid*Hybar))
B[n] = U[n] + sum(W[k] for k < n)
```

Require B[n+1] <= B[n]*(1+1e-5) every step and absolute drift from B[0]
<= 1e-4 times B[0] throughout. Also require U[n] <= U[0]*(1+1e-5)
throughout and U[3000] < 0.1*U[0]. These bound spurious energy input
and require actual absorption. Report the largest raw increase in U too.
Directional split work can have either sign locally. The work term follows
by multiplying the electric update by Ebar and averaging the two adjacent
magnetic updates against Hmid. Compute it from fields and analytic rates,
never by subtracting measured energies.

## Rust versus NumPy parity

Each case runs in pytest with a target budget of 1 second. Use the defaults
above and share identical f32 input arrays promoted to f64 for NumPy. Use
`p = sin(2*pi*x/W)*cos(2*pi*y/H)` at sample coordinates for width W and height H.
Compare every indicated element after each listed stage, including edges.
Require `abs(rust-reference) <= k * 2^-23 * (1 + abs(reference))`.
One f32 spacing at unity is 2^-23. The absolute floor protects zeros.
Allow 32 spacings for short stencils, 64 for interpolation or split damping,
and 256 for repeated pressure updates. These are initial error budgets for
unit-scale data. Record worst errors before changing any bound.

| Test | Setup and operation | Compared outputs | k |
|---|---|---|---|
| PT-P01 advection | 32x24 periodic, constant velocity (1.25,-0.75), dye p, one advection | Dye including wrapped samples | 64 |
| PT-P02 projection | 32x24 closed, x velocity p, y velocity zero, clamp walls, 32 sweeps | Pressure impulse after subtracting its spatial mean, both corrected velocities and divergence | 256 |
| PT-P03 Yee update | 32x24 periodic, eps=2, Ez=p, one full step | Hx and Hy at half time, then Ez | 32 |
| PT-P04 absorption | 64x64 absorbing all sides, initialize each split to p/2 except zero PEC, one full step | Both split fields, summed Ez and both magnetic fields including corners | 64 |

## Integration

- **PT-R01 replay** (cargo test, 2 seconds). Repeat the first 100 steps of PT-F02
  and PT-E03 with one and four Rayon threads in the same build. Compare all field
  bytes after each step. Require exact equality to detect scheduling dependence.
- **PT-U01 user interface** (cargo test, 5 seconds). Launch the app separately
  for each mode with an offscreen render target, no physical display or input.
  Use PT-F03 with a localized dye tracer instead of uniform left dye (unit
  Gaussian at (29,24), standard deviation 2, restricted to x<32), and PT-E03
  for waves. Step once per frame and display dye or Ez respectively. Require exit
  code zero, exactly eight completed frames per mode and nonuniform first and
  changed last pixel buffers. This catches empty renders and stalled updates.
  Counting window callbacks alone cannot verify presentation.

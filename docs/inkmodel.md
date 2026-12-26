# Ink diffusion model

The mathematical model for wet ink laid without bristles: how ink laid by the brush diffuses into absorbent paper, carries its carbon along the paper's fibres, leaves it in the fibres and dries. It is built on **Wang and Rokne 2007**, *Pressure Based Ink Diffusion Model for Real-Time Simulation of Chinese Calligraphy* (GRAPP 2007, 271–276), implemented as the paper states it. Where the paper leaves a choice open, or something had to be added for ETC, §12 says so.

The code is `engine/crates/engine/src/cmd/rasterpaint/inkflow.rs`. `paint.stroke` uses it when `inkLoad` is above 0 and the stroke is not a wet bristle one. The app's Ink Brush always paints with bristles, which `rasterpaint/bristle.rs` and the `ink-sim` crate simulate instead (its ticks run on several threads with the same result for any number of them; `ink-sim/src/water.rs` says how); the Brush tool paints dry.

The model has two layers. Ink the brush lays first pools on the paper's surface, where it flows, levels out, darkens at its edges and settles its pigment (S1–S8, built on **Curtis et al. 1997**, *Computer-Generated Watercolor*, §4.2–4.6). The paper absorbs the surface water over time, and that water diffuses through the fibres (§1–7, Wang and Rokne). **The surface layer is not built yet:** in the current code the brush lays ink straight into the paper (§2).

## Surface water (pooling)

The surface layer uses the same cells as the paper (§1). Velocities live on the cell edges (a staggered grid); all other quantities live at cell centres. Curtis writes $u_{i+.5,j}$ for the velocity on the edge between cells $(i,j)$ and $(i+1,j)$. A quantity at a centre or edge where it isn't stored is the mean of its two neighbours, e.g. $p_{i+.5,j} = (p_{i,j} + p_{i+1,j})/2$.

### S1. Quantities

| Symbol | Meaning |
| --- | --- |
| $M$ | wet-area mask: 1 where the surface is wet, else 0 |
| $u, v$ | water velocity in $x$ and $y$, on cell edges |
| $p$ | surface water at a cell (Curtis's pressure; the depth of the pool) |
| $g$ | carbon suspended in the surface water |
| $d$ | carbon deposited in the paper (shared with the paper layer, §6) |
| $h$ | paper height, $0 < h < 1$: ETC's paper grain |
| $\mu, \kappa$ | viscosity and viscous drag, 0.1 and 0.01 (Curtis's values) |

### S2. The brush

A dab covering a cell $f$ more, with $u_b$ of the brush's ink left, adds water $W f u_b / b^2$ to $p$ and carbon $\chi$ times that to $g$, and sets $M = 1$ there. This replaces laying ink straight into the paper's reservoir (§2). Where the brush passes over a pool that is still wet ($M$ already 1, from this stroke or one still drying), the new water joins the pool, so strokes laid wet-on-wet mix in the water instead of glazing.

### S3. Moving water (Curtis §4.3)

Each step runs `UpdateVelocities`, `RelaxDivergence` and `FlowOutward`, in that order.

**Velocities** follow the shallow-water equations (Curtis eqs. 1, 2):

$$\frac{\partial u}{\partial t} = -\left(\frac{\partial u^2}{\partial x} + \frac{\partial uv}{\partial y}\right) + \mu \nabla^2 u - \frac{\partial p}{\partial x} - \kappa u$$

$$\frac{\partial v}{\partial t} = -\left(\frac{\partial v^2}{\partial y} + \frac{\partial uv}{\partial x}\right) + \mu \nabla^2 v - \frac{\partial p}{\partial y} - \kappa v$$

The paper's slope first pushes the water downhill, $(u, v) \leftarrow (u, v) - \nabla h$, so it streaks along the paper's texture. The equations are solved forward by Euler steps of $\Delta t = 1 / \lceil \max |u|, |v| \rceil$, so no velocity exceeds one cell a step. On the edge between $(i,j)$ and $(i+1,j)$:

$$A = u_{i,j}^2 - u_{i+1,j}^2 + (uv)_{i+.5,j-.5} - (uv)_{i+.5,j+.5}$$

$$B = u_{i+1.5,j} + u_{i-.5,j} + u_{i+.5,j+1} + u_{i+.5,j-1} - 4u_{i+.5,j}$$

$$u'_{i+.5,j} = u_{i+.5,j} + \Delta t\,(A - \mu B + p_{i,j} - p_{i+1,j} - \kappa u_{i+.5,j})$$

and the same for $v$ with $x$ and $y$ swapped. After each Euler step the velocity on any edge of a cell outside $M$ is set to 0, so the water stays inside the wet area.

**Relaxation** (Curtis §4.3.2): the divergence of the velocity is spread to the neighbours until it is below $\tau$, at most $N$ passes. For each cell, $\delta = \xi\,(u_{i+.5,j} - u_{i-.5,j} + v_{i,j+.5} - v_{i,j-.5})$; then $p_{i,j} \mathrel{+}= \delta$, and the cell's four edge velocities are moved by $\delta$ to cancel it. $N = 50$, $\tau = 0.01$, $\xi = 0.1$. A change anywhere in the pool is felt across it, and the water levels: a pool fed dab by dab evens out instead of keeping each dab's mound.

**Edge darkening** (Curtis §4.3.3): water near the pool's edge evaporates faster, and the interior's water flows outward to replace it, carrying carbon to the edge. This is the flow Deegan et al. 1997 measured in drying drops whose edge is pinned. With $M'$ the mask blurred by a $K \times K$ Gaussian:

$$p \leftarrow p - \eta\,(1 - M')\,M$$

$K = 10$ cells; $\eta$ from the Dark edge setting (S7), 0.01 to 0.05 in Curtis's examples.

### S4. Moving carbon (Curtis §4.4)

The suspended carbon moves with the water. With the same $\Delta t$, each cell sends $\max(0, u_{i+.5,j})\,g_{i,j}$ to its right neighbour, likewise through its other three edges along each outgoing velocity, and loses what it sends.

### S5. Settling (Curtis §4.5)

Carbon settles out of the water into the paper and is lifted back, at rates set by its density $\rho$, staining power $\omega$ and granulation $\gamma$. For each wet cell:

$$\text{down} = g\,(1 - h\gamma)\,\rho, \qquad \text{up} = \frac{d\,(1 + (h - 1)\gamma)\,\rho}{\omega}$$

each clamped so neither $d$ nor $g$ exceeds 1; then $d \mathrel{+}= \text{down} - \text{up}$ and $g \mathrel{+}= \text{up} - \text{down}$. With granulation, carbon settles in the paper's hollows (low $h$) and is lifted from its peaks. Lifting also lets a wet stroke take up carbon already settled where its pool spreads, which blends it.

### S6. Into the paper (Curtis §4.6, with Wang and Rokne's paper)

Each wet cell's paper absorbs surface water at rate $\alpha$: $\Delta = \min(\alpha, p, C - w)$ moves from $p$ into the cell's water $w$, carrying carbon at the pool's concentration $g / p$. Curtis's capillary layer is replaced by Wang and Rokne's: the cells under a pool are the source region (§2), and what the pool gives them is what flows on into the fibres (§3–6). A cell leaves the source region when its pool has gone.

The paper can widen the pool (Curtis's backruns): a cell beside the pool whose paper water exceeds $\sigma C$ joins $M$, so surface water can flow over paper that is already damp. $\sigma = 0.5$.

When a cell's pool is gone, by absorption or evaporation, the carbon still suspended there deposits, $d \mathrel{+}= g$, and the cell leaves $M$.

### S7. Settings

| Setting | Constant | Mapping | Curtis's values |
| --- | --- | --- | --- |
| Load | $W$ | water a fully covered cell gets, as §8 | — |
| Ink density | $\chi$ | carbon per unit of water | — |
| Absorbency | $\alpha$ | $0.002 + 0.05\,x$ per step (also $p_0$, §8) | — |
| Fixing | $\omega$ | $1 + 9\,x$ | 1 to 9.3 |
| Granulation | $\gamma$ | $x$ | 0.08 to 0.91 |
| Dark edge | $\eta$ | $0.05\,x$ | 0.01 to 0.05 |
| — | $\rho$ | 0.05 | 0.01 to 0.09 |

The Dark edge setting moves from the paper layer to the pool. Wang and Rokne's boundary balance (§7) is then always applied in full, $\beta' = \beta$: their dark edge comes from treating the laid ink as still, which the pool replaces.

### S8. Time and cost

The surface layer runs on the cells inside the pool's bounding box plus $K$, once per paper step (§11), before the paper's step. Curtis's simulator was not interactive; ETC keeps it live by limiting it to the wet region. A stroke still draws as it is laid, and the pool is shown as it flows.

## 1. Paper

The paper is a grid of square cells. Each cell is a node, a reservoir that stores the ink flowing into it, joined to its 4 neighbours by edges. Each edge is a pipe, a bundle of capillaries. A cell passes ink on along its edges only once it is full. All cells have the same volume, $C$ (`CAP` = 1).

Each edge has a fibre density (eq. 1):

$$\rho_e = \bar\rho + 2\,\sigma\,(U - \tfrac12), \qquad U \sim \mathcal U(0,1),\quad \bar\rho = 1$$

The paper uses $\sigma = 0.2$, so densities lie between 0.8 and 1.2. A cell's own fibre density is the mean of its 4 edges, $\rho_c = \frac14 \sum \rho_e$. The random numbers are hashed from each edge's position in the document, so the paper is fixed to the canvas: the same in every splotch and at every zoom.

## 2. The source region

The cells the brush lays ink on form the source region, a reservoir (§5.2). A dab covering a pixel $f$ more, with $u$ of the brush's ink left, adds ink $W\,f\,u / b^2$ to its cell, with carbon $\chi$ per unit of ink ($W$ from Load, $\chi$ from Ink density, $b$ the cell size in pixels). Ink already in the cell joins the reservoir.

Each connected source region is one reservoir: the ink in it is uniformly distributed and flows out from its boundary (§6), at pressure 0 (§5.2). A reservoir has ink to give while it holds more than its own cells can, $\sum w > C\,N_s$. Once it doesn't, it stops being a source: the ink left is shared evenly by its cells, and the carbon stays where it was laid.

## 3. Pressures

Darcy's law (eq. 2) gives the flux through an edge, $Q = K\,J\,S$, with $K$ the diffusion coefficient, $S$ the cross section and $J$ the pressure gradient. Between nodes $m$ and $m+1$ a length $L$ apart (eqs. 3, 4):

$$Q_m = K_m S_m \frac{p_m - p_{m+1}}{L_m}$$

$K$ and $S$ are linear in the edge's fibre density: $K = K_0 \rho_e$, $S = S_0 \rho_e$. With $L$ one cell, each edge's conductance (eq. 10) is

$$c = \frac{K S}{L} = K_0 S_0\, \rho_e^2$$

Ink is conserved at every full node (eq. 9), so at each one (eq. 11):

$$c_1 p_{m+1,n} + c_2 p_{m,n+1} + c_3 p_{m-1,n} + c_4 p_{m,n-1} - (c_1 + c_2 + c_3 + c_4)\, p_{m,n} = 0$$

Boundary conditions:
- The source region's nodes are at pressure 0.
- The front's nodes are the cells not yet full beside the network. They are held at the capillary suction, $-p_0\,\rho_c$. The paper allows the front's pressure to be a function of the cell's fibre density.

Moving the known pressures to the right gives $\hat A\,\hat P = B$ (eq. 14) for the full cells between. It is solved each step by conjugate gradients (Jacobi preconditioned, at most 40 iterations), starting from the last step's pressures.

## 4. Flow and evaporation

Each edge's flux follows from the pressures (eq. 4), out of the source and the full cells, towards lower pressure. The evaporation of water is subtracted from the flux of each edge (§5.3, step 5): an edge delivers $\max(Q - E, 0)$.

A full cell passes on what reached it, split among its outgoing edges in proportion to their fluxes. The cells are taken from the highest pressure to the lowest, so each cell is reached after every cell feeding it. A reservoir pays the full flux of its boundary edges.

## 5. The front and the step

A front cell keeps the ink it receives. Once full it joins the network and its pressure is solved from the next step (§5.3, step 6).

The paper times each step by when the next front cell fills. ETC steps at a fixed rate and shortens a step only as far as needed: no full cell may pass on more than it holds, and no reservoir may give more than it has to spare. Every edge's flux in the step is scaled alike, so the full cells still conserve ink.

## 6. Carbon

The carbon particles are taken to be all the same size, so the ink's density is the number of particles in it (§6). The ink carries carbon at the concentration of the cell it leaves; a reservoir's concentration is its carbon over its ink.

- **Absorption:** as ink arrives at a cell, the fibres absorb a fraction $a\,\rho_c$ of its carbon into the deposition layer. The rate is proportional to the local fibre density and independent of the flow's speed. The paper uses an average rate of 0.2. The rest stays suspended in the cell's ink and flows on, so the ink fades along its path.
- **Evaporation:** the carbon in water that evaporates on an edge stays in the fibres of the cell it left.
- **Drying:** when no source has ink left, the diffusion stops (§5.3, step 8). The water evaporates, and all the carbon left in each cell deposits there.

## 7. The dark edge

The ink in the source region is taken to be still, so the fibres just outside it absorb the most carbon, leaving a dark edge at the initial boundary. The paper balances it (eqs. 15, 16). With $d_s$ the mean carbon of the source region, $d_0$ the mean at the initial boundary, $\sum d$ the diffused region's total and $N_s$ the source's cell count:

$$\beta = \frac{d_s + \frac{1}{N_s}\sum d}{d_0 + \frac{1}{N_s}\sum d}, \qquad d_0\,\beta = d_s + (1 - \beta)\,\frac{1}{N_s}\sum d$$

The diffused region is scaled by $\beta$, and the carbon taken from it is shared evenly by the source's cells. The Dark edge setting keeps part of the edge: $\beta' = 1 - (1 - \beta)(1 - e)$. $\beta$ is only used to darken less, $\beta \le 1$. It is recomputed each step, so the balance shows while the ink spreads.

## 8. Settings

| Setting | Constant | Mapping | Paper's value |
| --- | --- | --- | --- |
| Load | $W$ | $4 \times$ load cell volumes a fully covered cell | amount of ink |
| Ink density | $\chi$ | carbon per unit of ink | 1 |
| Absorbency | $p_0$ | $0.25 + 1.5\,x$ | set by experiment |
| Spread | $K_0 S_0$ | $0.8\,x$ (0: the ink stays where it was laid) | set by experiment |
| Feathering | $\sigma$ | $0.4\,x$ | 0.2 |
| Fixing | $a$ | $0.4\,x$ | 0.2 |
| Granulation | — | the absorption rate varies with the paper grain $g$: $a\,\rho_c\,(1 + x(2g - 1))$ | — |
| Drying | $E$ | $0.002 + 0.03\,x$ per edge per step | — |
| Dark edge | $e$ | share of the dark edge kept, §7 | balanced |

## 9. Paper memory (wicking)

Paper that water has been through has lost its sizing, so later ink runs along it by capillary action and carries its carbon with it. Each paint splotch keeps a greyscale map of the wettest each pixel has been, saved in the `.etc` file with the layer (node extras `wetted`, image blob `{splotch}~wet`). It is never cleared.

A cell's memory $m$ is the most any splotch of the same layer remembers there. An edge between cells with memories $m_i, m_j$ carries ink $1 + 3\,\frac{m_i + m_j}{2}$ times as freely (`WICK` = 4). Each stroke's water is added to the map when it settles, in the same undo step as its pixels.

## 10. Colour and glazing

The colour intensity is proportional to the carbon density (§6): each channel lets through $1 - t\,(1 - k)$, with $t = \min(d / d_{full}, 1) \times$ opacity and $k$ the ink's colour at full density, $d_{full} = 1$. The ink multiplies what the layer already holds (`glaze` in `rasterpaint.rs`), so ink over dried ink darkens, as transparent ink does.

## 11. Resolution and time

- **Cells** are 1 document point (`FIBRE_POINTS`), or one splotch pixel when pixels are larger. The grid holds the region the ink has reached plus a 48-cell margin, grown as the network nears its edge, at most 2.5 million cells.
- **Time:** 0.12 steps a millisecond. A stroke dries live after release for at most 4 s (`RasterStrokeTool.MAX_DRYING_MS`), then settles at once (at most 6000 steps) and is kept as one undo step. A new stroke, undo, redo, save or changing tool settles a drying stroke first. A new stroke moves earlier wet ink on by the time since that stroke was kept (`idle`), not by what the simulation lagged behind the clock.

## 12. Where ETC departs from the paper

1. **Front pressure sign:** the paper sets the source to 0 and the front to "a constant pressure $p_0$" and says the flow is driven by capillary attraction at the front. ETC writes the front's pressure as $-p_0\,\rho_c$, a suction, so ink flows from the source to the front.
2. **Reservoir per region:** the paper has one source region. A stroke can lay several disconnected ones, and each is its own reservoir. Within a region, the ink leaving is taken from every cell in proportion, so the brush's texture (bristles, grain, dry brush) is kept in the carbon that stays.
3. **Step length:** fixed rate, shortened when needed (§5), rather than stepping to each front cell's fill time.
4. **Flow order:** full cells pass on what reached them, in pressure order (§4). Subtracting evaporation from each edge otherwise has full cells passing on ink they never received.
5. **Granulation** varies the absorption rate with the paper grain. The paper notes that a randomised absorption rate models percolation, but gives no formula.
6. **Paper memory** (§9) is not in the paper. It is ETC's wicking.
7. **The surface layer** (S1–S8) is Curtis et al. 1997's shallow-water layer, not part of Wang and Rokne. Where the two meet, ETC chooses:
   - absorbed surface water carries the pool's suspended carbon into the paper (Curtis's capillary water carries no pigment);
   - the paper layer replaces Curtis's capillary layer;
   - a pool's carbon deposits when its water is gone;
   - Curtis's colour model (Kubelka–Munk) is not used; §10 stays.

## 13. Testing

- **Unit tests** in `inkflow.rs`:
  - ink spreads past where it was laid, and dries;
  - it fades along its path;
  - more ink spreads further;
  - feathering roughens the edge;
  - it wicks along wetted paper;
  - no spread keeps it in place;
  - the dark edge is balanced unless kept;
  - the colour at full density.
- **Surface layer tests:** water stays inside the wet area; a pool levels out; its edge darkens with Dark edge; carbon follows the flow; granulation settles carbon in the paper's hollows; a wet stroke over a wet pool mixes into it; the pool drains into the paper, and damp paper widens it.
- **Bridge test:** the paper's memory is saved and survives a save and load.
- **Replay:** the strokes of the calligraphy video the owner sent (`青梅`), with the pen's path, timing and pressure recovered from the footage, replayed at 2000 × 2000. The ink is compared with the video's by shape (intersection over union of the ink masks), density (mean luminance of the ink against the paper) and texture.

## References

- Wang, Y., Rokne, J. 2007. Pressure Based Ink Diffusion Model for Real-Time Simulation of Chinese Calligraphy. *Proc. GRAPP 2007*, 271–276.
- Curtis, C. J., Anderson, S. E., Seims, J. E., Fleischer, K. W., Salesin, D. H. 1997. Computer-Generated Watercolor. *Proc. SIGGRAPH 97*, 421–430.
- Deegan, R. D., Bakajin, O., Dupont, T. F., Huber, G., Nagel, S. R., Witten, T. A. 1997. Capillary flow as the cause of ring stains from dried liquid drops. *Nature* 389, 827–829.
- Darcy's law, as used in groundwater hydrology for flow through porous media (Wang and Rokne §5.1).

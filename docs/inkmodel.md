# Ink diffusion model

The mathematical model for the raster Brush's ink: how wet ink laid by the brush is absorbed into the paper, spreads through its fibres, carries and deposits its pigment, darkens at its edges and dries. It replaces tuning the Brush's texture settings by hand to look like ink: the look comes from simulating the ink.

It combines published models, adapted to ETC's splotch grid and to real-time painting on a tablet:

1. **Curtis et al. 1997**, *Computer-Generated Watercolor* (SIGGRAPH): the three-layer model (surface water, pigment deposition, capillary layer), pigment adsorption and desorption, capillary spreading through cells of varying capacity, edge darkening by extra evaporation at the wet edge, and Kubelka–Munk compositing.
2. **Wang and Rokne 2007**, *Pressure Based Ink Diffusion Model for Real-Time Simulation of Chinese Calligraphy* (GRAPP): Xuan paper as a network of capillary bundles between cells, flow by Darcy's law, fibre density per edge, and carbon absorbed in proportion to the local fibre density.
3. **Chu and Tai 2005**, *MoXi: Real-Time Ink Dispersion in Absorbent Paper* (SIGGRAPH / ACM TOG 24(3)): percolation through disordered paper with a per-site **blocking factor**, pinning of the wet front, and surface, flow and fixture layers for the ink.
4. **Deegan et al. 1997**, *Capillary flow as the cause of ring stains from dried liquid drops* (Nature 389): why edges darken. With a pinned edge, the evaporative flux diverges at the edge as $J(r) \sim (R - r)^{-\lambda}$, $\lambda = \frac{\pi - 2\theta_c}{2\pi - 2\theta_c}$ ($\theta_c$ the contact angle). Liquid evaporating there is replaced from the interior, and that outward flow carries the pigment to the rim.
5. **Lucas–Washburn** capillary penetration, $l(t) = \sqrt{\gamma r t \cos\theta / (2\eta)}$: the rate of absorption falls as the paper fills. **Darcy's law** for flow through the paper's pores: $Q = K S \, \Delta p / L$.

## 1. Grid and fields

The simulation runs on the stroke's splotch grid (`engine/crates/engine/src/cmd/rasterpaint.rs`), over the cells the ink has reached and a margin round them. A cell is one splotch pixel, or a block of $b \times b$ pixels when the zoom makes cells smaller than the paper's fibres need (§8). Each cell $i$ holds:

| Field | Meaning | Range |
| --- | --- | --- |
| $w_i$ | water standing on the surface | $\ge 0$ |
| $s_i$ | water held in the paper's pores | $0 \le s_i \le c_i$ |
| $g_i$ | pigment suspended in the surface water | $\ge 0$ |
| $q_i$ | pigment carried by the water in the pores (the flow layer) | $\ge 0$ |
| $d_i$ | pigment fixed to the fibres (the deposit) | $\ge 0$ |
| $M_i$ | wet: water has reached the cell | 0 or 1 |

The paper gives each cell (fixed for a canvas, from the paper texture of §2):

| Field | Meaning |
| --- | --- |
| $c_i$ | capacity: the fraction of the cell's volume the pores hold |
| $\rho_i$ | fibre density |
| $h_i$ | surface height (the paper's tooth) |
| $\theta_i$ | the local fibre direction |
| $\kappa_{ij}$ | conductance of the fibres joining cell $i$ to its neighbour $j$ (8 neighbours) |

## 2. Paper

Following Wang and Rokne, each edge $(i,j)$ is a bundle of capillaries with a fibre density

$$\rho_{ij} = \bar\rho + 2\sigma_\rho \,(U_{ij} - \tfrac12), \qquad U_{ij} \sim \mathcal U(0,1)$$

and each cell's density is the mean of its edges', $\rho_i = \frac1n \sum_j \rho_{ij}$. Defaults: $\bar\rho = 1$, $\sigma_\rho = 0.2$.

Real Xuan paper's fibres are long and lie in directions, which is what makes ink feather along them. So the conductance of an edge grows when it runs along the local fibre direction:

$$\kappa_{ij} = \kappa_0 \,\rho_{ij}\,\bigl(1 + a \cos^2(\phi_{ij} - \theta_i)\bigr) \,/\, L_{ij}$$

where $\phi_{ij}$ is the direction from $i$ to $j$, $L_{ij}$ its length (1 or $\sqrt2$), and $a \ge 0$ the anisotropy. $\theta$ is a smooth random field (low-frequency noise), and $h$ and $c$ come from the paper grain (the Brush's `inkmaps::paper_grain`, or a texture):

$$c_i = c_{\min} + (c_{\max} - c_{\min})\,h_i \qquad \text{(Curtis 4.1)}$$

MoXi's blocking factor is the inverse view of the same thing: a site with low $\kappa$ blocks the flow. A **sized** paper (treated with alum, less absorbent) has a smaller $\kappa_0$ and absorption rate $\alpha$ (§4).

## 3. The brush lays ink

Each dab the Brush places already has a footprint (the round or bristle tip's coverage $f_i \in [0,1]$ after the dab's shape, grain and dry-bristle factors). It now also carries ink. With $W$ the water a full dab lays (the brush's **load**, scaled by the dab's flow and the pen's pressure), $\chi$ the ink's pigment concentration, and $R \in [0,1]$ the ink left in the brush (the dry brush reservoir, which runs down along the stroke):

$$w_i \mathrel{+}= W R f_i, \qquad g_i \mathrel{+}= \chi\, W R f_i, \qquad M_i \leftarrow 1 \text{ where } f_i > 0$$

A dry brush ($R$ small, or a bristle out of ink) lays little water. With little water there is little spreading, so the white streaks of flying white (飞白) stay sharp. On a high point of the paper ($h_i$ above a threshold that rises as $R$ falls) a nearly dry brush lays nothing, which is Curtis's drybrush rule (4.7).

## 4. Absorption into the paper

Surface water soaks into the pores at a rate that falls as they fill. This is the Lucas–Washburn behaviour, a fast start that slows as the paper saturates:

$$\Delta a_i = \min\bigl(w_i,\; \alpha\,(c_i - s_i)\,\Delta t\bigr), \qquad w_i \mathrel{-}= \Delta a_i,\quad s_i \mathrel{+}= \Delta a_i$$

The pigment goes down with the water in the same proportion (carbon particles, 10–150 nm, pass into the pores):

$$\Delta q_i = g_i \,\frac{\Delta a_i}{w_i + \Delta a_i}, \qquad g_i \mathrel{-}= \Delta q_i,\quad q_i \mathrel{+}= \Delta q_i$$

$\alpha$ is the paper's **absorbency**. Raw Xuan paper is high, sized paper low.

## 5. Spreading through the fibres

Water in the pores flows from fuller to emptier cells along the fibres. This is Darcy's law on the capillary network (Wang and Rokne, eq. 3–4), with the pressure difference taken as the difference in relative saturation $\psi_i = s_i / c_i$, as an unsaturated (Richards-type) flow:

$$F_{i\to j} = \kappa_{ij}\, D(\bar\psi_{ij})\,(\psi_i - \psi_j)\,\Delta t, \qquad D(\psi) = D_0\,\psi^{\,n}$$

$\bar\psi_{ij}$ is the mean of the two cells and $D$ the hydraulic conductivity, which rises steeply with saturation (Brooks–Corey, $n \approx 3$). So a nearly dry region barely conducts, and the spread slows and stops by itself. Flow is only positive ($F_{i\to j}$ is applied when $\psi_i > \psi_j$), never more than $j$ has room for nor more than $i$ can give:

$$F_{i\to j} \leftarrow \min\bigl(F_{i\to j},\; \tfrac18 (s_i - \sigma_{\text{give}} c_i),\; c_j - s_j\bigr)$$

**Pinning (the wet front).** A dry cell ($M_j = 0$) takes water only once its wet neighbour is past a pinning threshold, $\psi_i > \psi_{\text{pin}}$, and then becomes wet. Cells with low capacity or poorly conducting fibres hold the front back, so the edge advances unevenly along the fibres: the feathered, hairy edge of ink on Xuan paper (MoXi's pinning, Curtis's $\sigma$/$\delta$ thresholds).

**Pigment goes with the water**, at the concentration of the cell it leaves (upwind), so ink moves without spreading faster than its water:

$$Q_{i\to j} = F_{i\to j}\,\frac{q_i}{s_i}$$

Carbon's own (Brownian) diffusion is much slower than the capillary flow and is left out. A coloured pigment of fine particles could add a Fick term $D_g \nabla^2 (q/s)$, as Sun et al. 2018 do.

The update for every cell is the sum over its 8 neighbours of what flows in less what flows out, applied together after each step (a conservative explicit scheme). It is stable when

$$\Delta t \;\le\; \frac{1}{2 \sum_j \kappa_{ij} D_0}$$

and each frame takes as many such steps as fit.

## 6. Deposition onto the fibres

As the ink moves, the fibres take carbon out of it at a rate in proportion to their density (Wang and Rokne §6), so ink grows lighter the farther it travels. This gives the grey halo beyond a dense core: the black border and grey zone that Kunii et al. 1995 describe.

$$\Delta d_i = \beta\,\rho_i\,q_i\,\Delta t, \qquad q_i \mathrel{-}= \Delta d_i, \quad d_i \mathrel{+}= \Delta d_i$$

Pigment in the surface water settles onto the paper as well, more in the paper's low spots, which is Curtis's granulation (4.5) with granularity $\gamma$:

$$\Delta d_i \mathrel{+}= \beta_s\, g_i\,(1 - \gamma h_i)\,\Delta t$$

Carbon ink is staining: once fixed it does not lift again. Curtis's desorption term, $d\,(1 + \gamma(h-1))/\omega$ with staining power $\omega$, is kept only for colours with a low $\omega$.

## 7. Evaporation and the dark edge

Water evaporates from the surface first, then from the pores:

$$w_i \mathrel{-}= \min(w_i,\, E_i \Delta t), \qquad s_i \mathrel{-}= \min\bigl(s_i,\, \max(0, E_i \Delta t - w_i)\bigr)$$

with an evaporation rate that is higher near the edge of the wet area. Deegan's flux, $J \sim (R-r)^{-\lambda}$, diverges at a pinned edge. Following Curtis (eq. 3), the distance to the edge is taken from a Gaussian blur $\tilde M$ of the wet mask over $K$ cells:

$$E_i = \varepsilon\,\bigl(1 + \eta\,(1 - \tilde M_i)\bigr) M_i$$

Water lost at the edge is replaced from the interior through the flow of §5 (the edge's $\psi$ drops), and that outward flow carries pigment to the rim, where it deposits: the dark edge. $\eta$ sets how dark the edge is. Curtis uses $K = 10$ and $0.01 \le \eta \le 0.05$ per step on its pressure; here $\eta$ is a multiple of the base rate $\varepsilon$.

**Drying.** When a cell's water is gone ($w_i + s_i < \epsilon$), whatever pigment is left in it fixes there: $d_i \mathrel{+}= g_i + q_i$, $g_i = q_i = 0$. The ink is dry when every cell is.

## 8. Resolution and time

The paper's fibres and the spreading have a physical size, so the model's lengths are in document points, not cells:

- **Cells:** a cell is $\ell$ points across, at most the fibre length scale $\ell_f$ (about 0.5 pt for Xuan paper drawn at its real size). At a splotch resolution of $r$ pixels a point, cells are $b = \max(1, \lfloor r\,\ell_f \rfloor)$ pixels a side, so a zoomed-in stroke doesn't run a needlessly fine grid. Conductances scale with $1/\ell^2$ so the spread in points is the same at any resolution.
- **Time:** simulated time is wall time. The ink spreads while the pen moves and keeps spreading after release until it dries. The simulation runs on the worker thread over the wet cells only, each frame advancing by the frame's elapsed time in stable substeps.

## 9. Colour

The colour comes from the fixed pigment (and any still moving) through Kubelka–Munk (Curtis §5). The ink's colour over white $R_w$ and over black $R_b$ give its absorption and scattering per unit of pigment:

$$a = \tfrac12\Bigl(R_w + \frac{R_b - R_w + 1}{R_b}\Bigr), \quad b = \sqrt{a^2 - 1}, \quad S = \frac1b \coth^{-1}\!\frac{b^2 - (a - R_w)(a - 1)}{b\,(1 - R_w)}, \quad K = S\,(a - 1)$$

A layer of pigment thickness $x_i = d_i + q_i + g_i$ reflects and transmits

$$R = \frac{\sinh(bSx)}{c}, \qquad T = \frac{b}{c}, \qquad c = a \sinh(bSx) + b\cosh(bSx)$$

and over the paper's own reflectance $R_p$ (the paper colour, with its texture) the cell shows

$$R_{\text{out}} = R + \frac{T^2 R_p}{1 - R R_p}$$

per colour channel. Thin ink shows the paper through it, dense ink saturates to the ink's full colour, and overlapping strokes darken where pigment piles up. These are the density variations of brush calligraphy. For plain black ink, $R_b \approx R_w \approx$ the ink's darkness.

## 10. Settings

What the Brush (and its presets) would set:

| Setting | Symbol | Meaning |
| --- | --- | --- |
| Load | $W$ | water a full dab lays |
| Ink density | $\chi$ | pigment in the water |
| Absorbency | $\alpha$ | how fast the paper drinks the water |
| Spread | $D_0, \kappa_0$ | how far the water runs in the paper |
| Feathering | $a$, $\sigma_\rho$, $\psi_{\text{pin}}$ | how much the edge follows the fibres |
| Fixing | $\beta$ | how fast the fibres take the pigment (high: sharp; low: long grey halo) |
| Granulation | $\gamma$ | pigment settling into the paper's tooth |
| Drying | $\varepsilon$ | how soon the ink stops moving |
| Dark edge | $\eta$ | how strongly evaporation at the edge draws pigment out |

The paper (its capacity, fibre density and direction, tooth) is a property of the canvas: the paper grain, or a paper texture.

## 11. Testing

The model is tested by replaying the strokes of the calligraphy video the owner sent (`青梅`): the pen's path, timing and pressure recovered from the footage, at 2000 × 2000. The replay's ink is compared with the video's, by shape (intersection over union of the ink masks), density (mean luminance of the ink against the paper) and texture (its spread), with the settings of §10 set from what the video shows rather than searched for blindly.

## 12. As built

The model is built in `engine/crates/engine/src/cmd/rasterpaint/inkflow.rs`, used by the raster Brush when its Load (`inkLoad`) is above 0. Where the build differs from the sections above, and why:

1. **Cells** are 1 document point (`FIBRE_POINTS`) or one splotch pixel when pixels are larger, and the grid holds only the region the stroke has reached plus a 48-cell margin, at most 2.5 million cells.
2. **Granulation (§6)** is surface water draining into the paper's low spots, carrying its pigment there (Curtis's paper-slope term, 4.3), within the wet area: $F = k_s\,\gamma\,(h_g - h_r)\,w_g / L$. Levelling the water's own height across the stroke as well left rings at each dab's front, so the flow is driven by the tooth alone.
3. **Conductivity (§5)** is linear in saturation, $D(\psi) = D_0\,\bar\psi$, scaled by the mean capacity of the two cells, rather than Brooks–Corey $\psi^3$: with $\psi^3$ the ink dried before it moved. Each exchange is capped by what the giver can give and the receiver can take, so the step can sit at six times the bound for the mean cell without the ink overshooting.
4. **Colour (§9)** is the transparent-ink limit of Kubelka–Munk ($S \to 0$): over white, each channel shows $e^{-k x}$, with $k$ set so the full density $x = 1$ shows the brush colour. The ink is laid over the splotch as premultiplied colour and alpha that give exactly that over white.
5. **Dark edge (§7)** follows Deegan directly: each wet cell near the edge evaporates $\varepsilon\,\eta\,(1 - \tilde M)$ more, and that water is taken from its most inward wet neighbour with the pigment it carries, so the edge holds its place and the pigment is left there. Raising the edge's evaporation alone dried the edge early with less pigment, and pushing the surface water outward (Curtis eq. 4) moved the front out instead of building a rim.
6. **Fixing and load:** the fibres take pigment over about 1.5 s rather than a fifth of a second, and a full brush lays about three times what the paper holds. With faster fixing or less water the pigment was held before the water could carry it, and the ink didn't run past where it was laid.
7. **Paper memory (wicking):** paper water has passed through stays opened: its sizing is gone, so later water runs along it by capillary action and carries its pigment with it, blending into the ink already there. Each paint splotch keeps a greyscale map, saved in the `.etc` file with the layer (node extras `wetted`), of the wettest each pixel has been, $\max \psi$; it is never cleared. A cell's memory $m$ is the most any splotch of the same layer remembers there. Soaked paper conducts as Spread 200 % does, $k_d(m) = k_d + (k_d^{open} - k_d)\,m$, independent of the Spread setting, and paper with $m \ge 0.05$ takes water without the wet front's pin. Each stroke's water is added to the map when it settles, in the same undo step as its pixels.
8. **Glazing (§9):** the settled ink multiplies what the layer already holds (`glaze` in `rasterpaint.rs`), so ink over dried ink darkens, as transparent ink does, rather than being laid over it like paint, which left a light outline wherever a stroke crossed dried ink.
9. **Time:** 0.12 steps a millisecond. A stroke dries live after release for at most 4 s (`BrushTool.MAX_DRYING_MS`), then settles at once (at most 6000 steps) and is kept as one undo step. A new stroke, undo, redo, save or changing tool settles a drying stroke first. Strokes don't run into each other while wet; each settles before the next begins.
10. **Settings → constants:** absorbency $\alpha = 0.02 + 0.4\,a$; spread $k_d = 6 \times 0.45 / \Sigma \cdot s$ ($\Sigma$ the sum of a cell's conductances at the most fibre density, anisotropy and capacity contrast); feathering: anisotropy $3f$, pin $0.05 + 0.35f$, fibre density spread $0.2 + 0.4f$; fixing $\beta = 0.0005 + 0.012\,x$, $\beta_s = 0.001 + 0.01\,x$; drying $\varepsilon = 0.0002 + 0.003\,d$; dark edge $\eta = 16e$; granulation $\gamma$, tooth $0.6\gamma$; load: $2W$ water a fully covered pixel; pigment $1.6\,\chi$ per unit of water.

## References

- Curtis, C. J., Anderson, S. E., Seims, J. E., Fleischer, K. W., Salesin, D. H. 1997. Computer-Generated Watercolor. *Proc. SIGGRAPH 97*, 421–430.
- Wang, Y., Rokne, J. 2007. Pressure Based Ink Diffusion Model for Real-Time Simulation of Chinese Calligraphy. *Proc. GRAPP 2007*, 271–276.
- Chu, N. S.-H., Tai, C.-L. 2005. MoXi: Real-Time Ink Dispersion in Absorbent Paper. *ACM Transactions on Graphics* 24(3), 504–511.
- Deegan, R. D., Bakajin, O., Dupont, T. F., Huber, G., Nagel, S. R., Witten, T. A. 1997. Capillary flow as the cause of ring stains from dried liquid drops. *Nature* 389, 827–829.
- Kunii, T. L., Nosovskij, G. V., Hayashi, T. 1995. A diffusion model for computer animation of diffuse ink painting. *Computer Animation '95*.
- Sun, M., Zhou, Z., Wang, Z., Ren, J., Han, Y. 2018. Fluid Computational Model for Mineral and Vegetal Pigments Diffusing in Chinese Color-ink Painting. *i3D 2018 Posters*.
- Washburn, E. W. 1921. The Dynamics of Capillary Flow. *Physical Review* 17, 273.

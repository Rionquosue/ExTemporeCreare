# Discrete water, pigment and momentum transport

**Reference model.** Follow `Water::tick`, `Job::run`, `Sender::sends` and `settle` in [water.rs](../../engine/crates/ink-sim/src/water.rs). One cell corresponds to one backing pixel. A transport tick advances 15 ms of simulated time.

## State and dependency order

For cell $i$, let $w_i$ be water, $c_i$ suspended pigment, $b_i$ bound pigment, $z_i$ developed pigment, $h_i$ hydration and $\mathbf m_i$ the two flow components. The paper supplies grain $g_i$, directional bed values and storage factor $B_i$. Developed pigment controls appearance and is not additional pigment mass.

All directed transfers read the old state. For direction $d$ from $i$ to $j$, define axis $a$, sign $\sigma_d$, storage coefficient $s$, and

$$
v_i=|m_{ix}|+|m_{iy}|,\qquad
f_i=\min(v_i/w_i,0.55),\qquad
p_{id}=\sigma_d m_{ia}.
$$

Only moving cells with $w_i\ge0.001$ can send. The available head and advected fraction are

$$
H_{ij}=[w_i-\max(w_j,sB_i)]_+,\qquad
A_{id}=\begin{cases}
f_i p_{id}/v_i & p_{id}>0,\\
0 & p_{id}\le0.
\end{cases}
$$

Here $[x]_+=\max(0,x)$. If both head and positive push vanish, the implementation returns no transfer. With directional permeability $K_{ij}$ from [paper coefficients](paper-coefficients.md),

$$
Q_{ij}=\min(K_{ij},0.17-0.25f_i)H_{ij},\qquad
F_{ij}=Q_{ij}+A_{id}w_i.
$$

## Suspended pigment

Let $e$ be entrainment and $\mu$ the scaled mixing coefficient. Mixing contributes only when $H_{ij}>0$ and $w_j>0.02$. Evaluate the destination ratio only in that branch.

$$
M_{ij}=\begin{cases}
\mu w_j[c_i/w_i-c_j/w_j]_+ & H_{ij}>0,\ w_j>0.02,\\
0 & \text{otherwise}.
\end{cases}
$$

The destination film and pinning multiplier are

$$
r=\operatorname{clamp}(2.5(b_j+c_j)B_j,0,1),\quad
L=1-\pi_p[1-r^2(3-2r)].
$$

Use $\pi_p=0$ when pinning is disabled. The directed transfer vector is

$$
T_{ij}=\left(F_{ij},\ L[(eQ_{ij}+A_{id}w_i)c_i/w_i+M_{ij}],\
\mathbf m_i F_{ij}/w_i\right).
$$

## Settlement and cost

In real arithmetic the provisional water, suspended pigment and flow state $U$ satisfies

$$
U_i^*=U_i+O_i+\sum_{j\in N(i)}(T_{ji}-T_{ij}),
$$

where $O_i$ is an outstanding transfer balance. A temporarily still cell defers its balance. Active cells settle evaporation, drag, fixation and optical development in that order. Newly wet cells receive deterministic sequence numbers. Actual floating-point sums follow sender wetting order, with outgoing subtractions at the cell's own turn. The compact equation does not authorize reassociation.

With $N_t$ moving cells per tick and $T$ ticks the primary neighbour loop visits at most $4\sum_{t=1}^{T}N_t$ directions. Boundary recomputation, receiving cells, tile preparation, copy-on-write and ordering newly wet cells add separate costs. A hypothetical 100,000 moving cells for 500 ticks means up to 200 million primary direction visits.

**Validation.** Use two-cell tests for downhill flow, opposing momentum, dry-edge wicking and pigment pinning. Verify transport cancellation before local losses. Repeat at a tile seam, a paper boundary and a temporarily paused cell.

[Optimization index](README.md) · [Validation protocol](profiling-and-validation.md)

# Fourier acceleration of homogeneous diffusion

**Experimental solver.** An FFT diagonalizes the translation-invariant periodic operator in this example. The [production transfer law](transport-model.md) has spatially varying, directed, state-dependent coefficients.

## Continuous and discrete models

For constant $D$, $\partial_t u=D\nabla^2 u$ gives

$$
\widehat u(\mathbf k,t+\Delta t)=e^{-D|\mathbf k|^2\Delta t}\widehat u(\mathbf k,t).
$$

To match a discrete explicit scheme in exact arithmetic, derive the multiplier from its actual stencil. On a periodic grid with spacing $h$, let $L$ be the dimensionless four-neighbour Laplacian and $r=D\Delta t/h^2$. The Fourier modes have eigenvalues

$$
\lambda_{pq}=-4\left(\sin^2(\pi p/N_x)+\sin^2(\pi q/N_y)\right).
$$

If $u_{n+1}=(I+rL)u_n$ with unchanged coefficients and no sources, then

$$
u_{n+m}=\mathcal F^{-1}\left[(1+r\lambda_{pq})^m\mathcal F(u_n)\right].
$$

The zero mode is unchanged, preserving total mass in real arithmetic. At $r\le1/4$ with $r\ge0$ the standard stencil is a convex combination. Exponential evolution and repeated explicit updates use different multipliers. A constant directional anisotropy can still use separate $r_x,r_y$ with $r_x+r_y\le1/2$.

## When the transform pays

For $N=N_xN_y$ and $A$ active cells per tick, test whether

$$
2c_F N\log_2 N+c_M N+C_{\rm pack}<m c_L A.
$$

A single local step is linear in active cells. Transforming a large mostly empty bounding box is usually unattractive. If every intermediate frame is required, account for every inverse transform.

## Limits and experiment

Variable permeability multiplies the field in space and couples frequencies. Retention, dry-edge wicking, pivoting momentum, pigment pinning and contact with new ink change the operator. The actual page has boundaries. A periodic transform can leak ink across the sheet. A cosine transform is an option only for a compatible, explicitly derived reflecting stencil.

First compare a periodic synthetic impulse, a constant field and a single sinusoid against the same explicit stencil at 1, 10 and 100 ticks. Check the zero mode, non-negativity, wraparound and maximum error. Next try a constant-coefficient inverse as a [preconditioner](implicit-integration.md) for a heterogeneous solve. Keep Fourier output outside the production path unless the complete fidelity checks pass.

Background on diagonalization is in [MIT OpenCourseWare, lecture 31](https://ocw.mit.edu/courses/18-065-matrix-methods-in-data-analysis-signal-processing-and-machine-learning-spring-2018/resources/lecture-31-eigenvectors-of-circulant-matrices-fourier-matrix/index.html).

[Optimization index](README.md) · [Validation protocol](profiling-and-validation.md)

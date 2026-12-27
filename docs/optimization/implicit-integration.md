# Implicit integration and linear solvers

**Experimental solver.** Isolate a linearized diffusion subproblem before considering any change to [directed ink transport](transport-model.md). The current rules do not automatically yield a symmetric operator.

## Derivation

Let $Lu$ be a frozen linear diffusion rate and $q$ external supply. With timestep $\Delta t$, backward Euler solves

$$
A u_{n+1}=b,\quad A=I-\Delta t L,\quad b=u_n+\Delta t q.
$$

For a dissipative eigenmode with $\lambda\le0$, the growth factors of forward and backward Euler are $1+\Delta t\lambda$ and $(1-\Delta t\lambda)^{-1}$. The latter remains bounded, but the factors differ. Even a converged solve changes the trajectory. At $\Delta t\lambda=-1$, forward Euler removes that mode and backward Euler keeps half.

## Solver selection

For reciprocal face weights $k_{ij}=k_{ji}\ge0$ and closed boundaries,

$$
x^TAx=\sum_i x_i^2+\Delta t\sum_{\{i,j\}}k_{ij}(x_i-x_j)^2>0
$$

for nonzero $x$, counting each undirected face once. This permits conjugate gradients. Check symmetry explicitly. For directed coefficients, evaluate GMRES or another nonsymmetric solver. Freezing coefficients requires outer iterations when wetness changes.

A constant-coefficient approximation $P=I-\Delta t D_0\nabla_h^2$ can be inverted with a compatible [spectral transform](fourier-diffusion.md). Test [multigrid](multigrid.md) for variable media. Alternating direction solves replace $A$ with $(I-\Delta t L_x)(I-\Delta t L_y)$ and introduce the extra term $\Delta t^2 L_xL_y$. Quantify this splitting error, especially along fibres.

## Evaluation

Use identical deposits and initial conditions. Measure residual $\|b-Au\|_2/\max(\|b\|_2,\epsilon)$, solve time, iteration count, memory, negative concentrations and conservation. Compare every visible tick against explicit transport, including dry contact lines. A small residual proves only agreement with the new linear system. Reject any loss of edge detail or temporal fidelity.

[Optimization index](README.md) · [Validation protocol](profiling-and-validation.md)

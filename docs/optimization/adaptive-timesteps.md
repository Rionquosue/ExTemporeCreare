# Adaptive time integration

**Experimental solver.** The production reference samples transport every 15 ms. The first safe scheduling experiment batches unchanged 15 ms updates while preserving their exact order. Larger physical steps require separate validation.

## Stability and error

For a symmetric linear four-neighbour diffusion step on spacing $h$, nonnegative stencil coefficients require

$$
0\le D\Delta t/h^2\le1/4.
$$

For frozen nonnegative directed rates $k_{ij}$, a sufficient donor budget for proportional transfer is $\Delta t\sum_j k_{ij}\le1$. Neither bound certifies the actual nonlinear pigment model. The code already budgets seepage and directed flow per tick. Multiplying those caps by a step ratio can overdraw a donor.

Compare one proposed step of duration $2\delta$ with two steps of duration $\delta$. For each state field $q$, compute

$$
E=\max_{i,q}\frac{|q_i^{(2\delta)}-q_i^{(\delta,\delta)}|}{a_q+r_q\max(|q_i^{(2\delta)}|,|q_i^{(\delta,\delta)}|)}.
$$

Choose positive absolute scales $a_q$ and relative scales $r_q$ for diagnostic experiments. Any state mismatch fails the exact production gate regardless of this score.

## Trial

1. Derive time-scaled rates for drag, evaporation, fixation, hydration and wetting. Check for threshold crossings with the [event scheduler](event-scheduling.md).
2. Never step across input, observation, undo, save or a change of paper. Keep the reference trajectory for rollback.
3. Reject steps that create negative mass, move a wet front too far or miss contact at a thin gap. Count the cost of rejected steps.
4. Check temporal differences during rewetting and pauses. An identical final screenshot alone cannot qualify a larger timestep.

[Optimization index](README.md) · [Validation protocol](profiling-and-validation.md)

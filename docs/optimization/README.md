# Wet ink optimization

This is a research plan for `inkflow` at [5de85be](https://github.com/Rionquosue/ExTemporeCreare/commit/5de85be). The equations describe the existing implementation or a proposed experiment as labelled. The [boundary transfer experiment](boundary-flux.md#engine-results) now includes measured results. Start with the [transport model](transport-model.md) and the [measurement protocol](profiling-and-validation.md). See also the [paper model](../inkmodel.md).

## Where to start

For two-second Wet strokes at 202.2 px on the API 35 emulator, the median cumulative `sheet.tick` time was 28.85 s. Tracing bristles took 5.91 s and fetching pixels took 1.41 s. Timings span work after pen-up. They cannot be added to infer latency. The simulator already uses sparse 8 × 8 tiles, parallel jobs, cached material data and changed regions.

A useful upper bound comes from measuring the fraction $p$ of the critical path affected by a change. If that part becomes $s$ times faster, the ideal overall speedup is

$$
S=\frac{1}{(1-p)+p/s}.
$$

For example, doubling the speed of a stage occupying 60% of a serial path yields only $1/0.7\approx1.43$ times overall. This example is hypothetical. Measure the path to visible ink separately from the path to a fully quiet process.

## Order of experiments

Each link describes a separate experiment. Change one variable at a time. Keep the reference implementation available throughout.

1. **Measure and remove unnecessary work.** [Zero-transfer proofs](zero-transfer.md), [cell classification](cell-classification.md), [paper coefficient caching](paper-coefficients.md) and [tile boundary reuse](boundary-flux.md). Start with the cheapest test that rejects the most work per nanosecond.
2. **Accelerate independent work.** [SIMD](simd.md) on dense tiles. Keep the sparse scalar path and the original accumulation order.
3. **Study long pauses.** [Evaporation](analytical-evaporation.md), [pigment fixation](analytical-fixation.md), [optical development](optical-development.md) and [event scheduling](event-scheduling.md). A closed form for a single quantity does not justify jumping the entire coupled state.
4. **Explore alternative solvers separately.** [FFT diffusion](fourier-diffusion.md), [implicit integration](implicit-integration.md), [multigrid](multigrid.md) and [adaptive timesteps](adaptive-timesteps.md). These change the numerical model unless equivalence is proved.
5. **Evaluate hardware offload.** [GPU and hybrid execution](gpu-compute.md). Include synchronization, transfers, battery use and thermal throttling in the decision.

## Acceptance rule

Keep paper resolution, bristle count, physical parameters, output sharpness and input samples fixed. For production, require identical reference states and images on each target, including pauses, interrupted strokes and undo. Reject a faster variant if it harms responsiveness or exceeds the memory budget. Treat any visually close but numerically different solution as experimental until explicitly accepted.

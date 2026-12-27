# GPU compute and hybrid execution

**Experimental backend.** Start from the exact [four-neighbour update](transport-model.md) and [boundary transfer scheme](boundary-flux.md). Keep physical state at backing-pixel resolution. Compare against the best CPU implementation on the same tablet.

## Break-even model

For $m$ ticks, active area $A$, transfer volumes $B_u,B_d$, bandwidths $v_u,v_d$ and synchronization cost $C_s$,

$$
T_G=B_u/v_u+m(C_{\rm dispatch}+A c_G)+B_d/v_d+C_s.
$$

The CPU costs approximately $T_C=mA c_C$ plus setup. GPU work pays only if $T_G<T_C$ and presentation deadlines improve. Shared memory on mobile can reduce copies but still requires synchronization and cache management.

## Prototype sequence

1. Pack active tiles with neighbour indices and old-state halos. Process a workgroup per tile. Use separate old and new state, or enforce equivalent snapshot semantics.
2. Write one directed transfer per face. Gather transfers in the same deterministic sender order as the CPU. Avoid unordered floating-point atomics. Preserve new-cell order, `owed`, mask boundaries and copy-on-write history.
3. Keep data resident across ticks. Transfer only changed areas needed for display. Profile stalls on undo, saves, switching tools and immediate new strokes.
4. Compare a hybrid CPU scheduler with GPU transport to full CPU execution. Switch backends only at a synchronized tick, with all authoritative fields present. Include the cost of switching in the measurement.

For $A$ cells, two states of $s$ bytes plus four 16-byte transfers per cell require roughly $A(2s+64)$ bytes before indices, masks and history. Consider recomputing edge values if storing them costs more bandwidth than it saves.

## Acceptance

Verify rounding, contraction, subnormal behaviour and exponentials per device. Compare raw state and images across workgroup sizes. Test device loss, app backgrounding and low memory. Measure GPU duration, wait time, UI composition, frame pacing, power and thermal throttling on physical hardware. Software rendering cannot establish a mobile GPU speedup.

[Optimization index](README.md) · [Validation protocol](profiling-and-validation.md)

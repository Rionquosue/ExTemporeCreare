# Event scheduling during pauses

**Research candidate.** The current [brush worker](../../components/tools/RasterStrokeTool.kt) already dries retained ink during pauses. The purpose of this experiment is to avoid unnecessary physical updates while keeping the next stroke responsive.

## Earliest dependency

For an isolated region let $t_0$ be its synchronized tick. A valid candidate endpoint must satisfy

$$
t_1\le\min(t_{\rm contact},t_{\rm deposit},t_{\rm threshold},t_{\rm observe},t_{\rm settings},t_{\rm input}).
$$

Here contact includes a possible change in incoming or outgoing flow. A missing future input time is unknown. Speculative work must remain interruptible and reversible.

Four-neighbour old-state transport propagates influence by at most one grid edge per tick. If a region is $d$ Manhattan edges from a disturbance, that disturbance cannot affect it before tick $t_0+d$. This bound does not eliminate internal movement, local chemistry or direct brush deposits.

## Experiment

1. Track synchronized time and generation per tile. Invalidate the tile and its dependency neighbours on deposit, rewetting, mask change or resumed deferred transfers.
2. Predict threshold crossings with [evaporation](analytical-evaporation.md). Verify the exact tick and the strictness of the comparison. Include pressure and film thresholds.
3. Initially run a shadow scheduler. Compare every promised quiet interval with actual per-tick transfers, callbacks and changed pixels.
4. Only skip a state transition proved to be an identity. Otherwise batch work with exact scalar replay before its first dependent read. This may save scheduling overhead even when it saves no arithmetic.
5. Bound each speculative slice by observed input delay. Include cancellation and recovery in profiling.

**Failure cases.** An isolated interior may still visibly develop. Two paused regions may reconnect. Replacing a chain of additions with one summed loss changes rounding. Verify pause lengths around 15 ms boundaries, instant undo, app backgrounding and a new pen-down inside the predicted interval.

[Optimization index](README.md) · [Validation protocol](profiling-and-validation.md)

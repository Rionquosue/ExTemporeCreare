# Separating transport and local chemistry

**Exact candidate.** The engine already maintains wet and temporarily still masks. Refine the work selected for each tick without changing any state transition. In particular, `still` has a specific meaning for deferred transfers and cannot be repurposed for sleeping cells.

## Tile algebra

Let $W$ and $S$ be 64-bit wet and still masks for an 8 × 8 tile. Define moving cells $M$, possible donors $D$, cells receiving transfers $R$ and cells with outstanding balances $O$.

$$
M=W\cap\overline S,\qquad D\subseteq M,\qquad
L=M\setminus(D\cup R\cup O).
$$

Build $D$ from the [zero-transfer proof](zero-transfer.md). Build $R$ from actual incoming transfer presence, including neighbouring tiles. Only classify $L$ after all incoming masks are known. A cell in $L$ can skip gathering and sorting gifts. Its chemistry still runs with the same zero initial balance.

| State | Work retained |
|---|---|
| Dry, untouched | No local work until contacted |
| Possible donor | Evaluate transport and settle |
| Receiver only | Gather ordered transfers and settle |
| Retained, isolated | Evaporate, damp flow, fix pigment and develop |
| Temporarily still | Preserve incoming balances for resume |
| Optically unchanged | Skip only the display update when proved safe |

Optical status overlaps transport status. Do not assume that an unchanged pixel implies static water.

## Cost model

For disjoint full-path and local-path counts $n_f,n_l$, per-cell costs $c_f,c_l$ and classification cost $C_m$, the saving relative to running both through the full path is

$$
\Delta C=n_l(c_f-c_l)-C_m.
$$

First measure the distribution of $n_l$ by paper, brush width and stroke age. The local path is worthwhile only if the measured saving is positive.

## Implementation and tests

1. Add shadow masks and count classifications without influencing output.
2. Invoke the existing `settle` for local cells, keeping cell iteration order and all changes to `moved`, `changed`, `reached` and water totals.
3. Exercise a wet interior that is reactivated by a neighbour, a paused border cell and a second crossing stroke. Verify the tick when a cell dries and the exact point it becomes visible.
4. Consider [event scheduling](event-scheduling.md) only after exact single-tick classification passes.

[Optimization index](README.md) · [Validation protocol](profiling-and-validation.md)

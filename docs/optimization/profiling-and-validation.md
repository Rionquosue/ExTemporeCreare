# Profiling and fidelity protocol

**Reference.** Use an unchanged `inkflow` checkout at 5de85be with the same compiler, target, release options, input clock, paper seeds and thread count as each variant. The Rust engine and Android editor answer different questions.

## Fixed host replay

From `engine/`, run the bridge example against the current checkout. Use a fresh output directory for each revision.

```sh
ETC_INK_THREADS=3 cargo run --locked --release -p etc-bridge --example inkflow_replay -- target/replay-baseline
```

Omit case names for all 15 cases, or append names such as `quick40 wet40 mixed` after the directory. Compare each case’s `.txt` records in order across revisions, excluding lines starting with `#` (encoded sizes). The `.times` files contain host timings. The harness checks thumbnail consistency internally. Cross-revision comparisons are separate. Matching sampled outputs alone cannot establish identical simulation state.

## Previous observations

Median accumulated engine section times in seconds for three successive two-second wave strokes in each document, at default zoom on a 2560 × 1600 API 35 x86-64 emulator with software graphics.

| Preset and size | Sheet ticks | Bristle tracing | Pixel retrieval | Brush advancement |
|---|---:|---:|---:|---:|
| Standard 40 px | 4.587 | 1.133 | 0.561 | 0.065 |
| Wet 40 px | 6.413 | 1.028 | 0.577 | 0.051 |
| Standard 202.2 px | 17.152 | 6.156 | 1.230 | 0.053 |
| Wet 202.2 px | 28.851 | 5.914 | 1.414 | 0.050 |

The columns are times, not counts. The large Wet series executed 1,076, 1,033 and 1,065 sheet ticks. Some timings overlap. These are successive strokes with different sheet history and work after pen-up. The first Standard run overlapped host replay. Treat these observations as prioritization evidence only.

## Instrumentation

Separate active tile selection, rim snapshots, sender creation, rejection, permeability, advection, pigment transfer, gift ordering, evaporation, fixation, visible development, allocation, copying and barriers. Use sampled stacks or worker-local counters in a separate diagnostic build. Avoid clock reads inside every neighbour visit. Measure uninstrumented timing separately.

Count possible directions, early rejects, actual transfers, zero-flow retained cells, exponentials, duplicated rim visits, moved cells and visible changes. Report each fraction with its denominator. For example,

$$
p_{\rm reject}=1-\frac{N_{\rm accepted}}{N_{\rm attempted}}.
$$

## Controlled comparisons

1. Replay Standard and Wet 40 and 202.2 px, quick sequences, dry brush, Xuan, Yunlong, zoomed ink, mixed content, masks, ordinary brushes, Pencil and filters. Include tiny dabs, large filled regions, very sparse tiles and rewetting. Use identical event streams, timings and random seeds.
2. Warm both binaries. Alternate baseline and variant order. Record individual runs, median paired ratios, dispersion, worker count, CPU load and memory. Check both short contact latency and long post-lift work. An optimization may shift cost between them.
3. For each candidate $A$ and $B$ measure baseline $T_0$, both singles and $T_{AB}$. Speedup is $T_0/T_{AB}$. Interaction in seconds is $T_{AB}-T_A-T_B+T_0$. Never add overlapping percentage savings.
4. Repeat promising combinations against the incumbent and remove one change at a time. Stop when further measured gains fall within noise or violate fidelity, latency or memory constraints. State the explored set and any untested hardware.

## Fidelity checks

The existing fixed replay covers 15 cases and 3,470 comparison records. Compare all sampled outputs, including thumbnails and intermediate results. Add raw state hashes per tick for water, suspended and bound mass, developed pigment, hydration, momentum, order, wet masks and deferred balances before claiming full state identity. Exercise 1, 3 and 6 workers where available.

After accounting for deposits, pending balances and explicit losses, check the water and pigment budgets. For an interval with no external inputs or deferred transfers,

$$
\Delta\sum_i w_i+E=0,\qquad \Delta\sum_i(c_i+b_i)=0
$$

in real arithmetic, with evaporated volume $E$. Compare measured rounding residuals against the original. Exclude visible pigment from total physical mass.

For experimental methods record maximum absolute error, mean squared error $N^{-1}\sum_i(x_i-y_i)^2$, structural similarity, wet-front displacement and time of first visible pigment. Require bitwise equality for production. Report the first differing tick and cell, including all neighbouring source values.

## Editor and device gate

Measure input to first visible mark, active stroke frame intervals, 95th and 99th percentiles, CPU time, GPU and layout phases, memory after 50 strokes and reopening, and idle redraws. Preserve resolution, sampling, paper, effects and canvas zoom. Disable or record adaptive quality. Include undo during drying, background recovery, reference-board gestures, low-memory and save/reopen tests. An emulator cannot certify a physical pen or thermal behaviour.

[Optimization index](README.md)

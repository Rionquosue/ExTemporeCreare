# Analytical evaporation during isolated intervals

**Research candidate.** [`settle`](../../engine/crates/ink-sim/src/water.rs) removes water after transfers. Hold settings constant, start just after settlement, and assume no deposits, fluxes or outstanding balances during the next $m$ ticks.

## Closed form

For drying multiplier $d\ge0$,

$$
w_{n+1}=w_n-\min(w_n,15(0.000033+0.00025w_n)d).
$$

Before terminal drying, set $a=1-0.00375d$ and $b=0.000495d$. The recurrence is $w_{n+1}=aw_n-b$. Shifting by $B=b/(1-a)=0.132$ gives

$$
w_{n+1}+B=a(w_n+B),\qquad w_m=(w_0+B)a^m-B.
$$

For $0<a<1$ the first tick at or below $\epsilon=10^{-6}$ in real arithmetic is

$$
n_{\rm dry}=\left\lceil\frac{\log((\epsilon+B)/(w_0+B))}{\log a}\right\rceil.
$$

An initially dry cell needs no steps. For $d=0$, there is no evaporation. For $a\le0$ use the clamped scalar step. Near $a=1$, compute the logarithm with `log1p(-0.00375*d)` for estimation. At termination the engine credits residual water to evaporation and zeros the cell.

## Worked example

For $d=1$ and $w_0=1$, $a=0.99625$. The first tick yields $0.995755$. At 100 ticks the unclamped expression is $1.132(0.99625)^{100}-0.132$. A 1.5 s interval thus has one power evaluation instead of 100 water recurrences. This says nothing about the total cost of pigment or rendering.

## Safe use

Use the formula first as an event predictor. Schedule checks for the first crossing of 2, 0.74, 0.24, 0.06, 0.02, 0.004, 0.001 and the dry threshold as applicable. Strict inequalities require checking neighbouring ticks. Stop earlier on contact, observation or a settings change.

The real-valued solution is not a bit-exact `f32` shortcut. Until bounded error and exact output are established, replay the original recurrence for authoritative state. Preserve flow drag, all pigment state, observation callbacks and the order of double-precision loss accumulation. Test one-tick and long intervals, near-zero drying, threshold equality and a new stroke just before predicted dryness.

[Optimization index](README.md) · [Validation protocol](profiling-and-validation.md)

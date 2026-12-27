# Analytical pigment fixation with pooling

**Research candidate.** This derives the fixation part of [settlement](../../engine/crates/ink-sim/src/water.rs) during a closed interval. No new suspended pigment enters and none leaves by transport. Fixation transfers it to bound pigment.

## Constant fixation

Let $c$ denote suspended pigment, $b$ bound pigment, and $k=0.0072(0.55+g)B_{\rm bed}\,\text{fixing}$. For constant rate and water at least 0.004 throughout, real arithmetic gives

$$
c_{n+1}=c_n-c_n(1-e^{-k})=c_ne^{-k},
$$

$$
c_m=c_0e^{-km},\qquad b_m=b_0+c_0-c_m.
$$

With pooling disabled the engine already stores a rounded fraction $f$ in `Fibres.fix`. The corresponding algebraic factor is $(1-f)^m$. Repeated rounded subtraction can still differ from either closed form.

## Pooling and evaporation

For pooling coefficient $p$, fixation depends on **post-evaporation** water. The first sample is $w_1$, not $w_0$.

$$
c_m=c_0\exp\left(-k\left[m+p\sum_{r=1}^m\min(w_r,2)^2\right]\right).
$$

Split off $q$ initial samples with $w_r\ge2$. These contribute $4q$. For the remaining $n=m-q$ steps define $A=w_q+0.132$, $B=0.132$ and $a$ from [evaporation](analytical-evaporation.md). Then $w_{q+j}=Aa^j-B$ and

$$
\sum_{j=1}^{n}w_{q+j}^2=
A^2\frac{a^2(1-a^{2n})}{1-a^2}
-2AB\frac{a(1-a^n)}{1-a}
+nB^2.
$$

For $a=1$, use $nw_q^2$. Close to one, compare stable evaluations using `expm1` to direct sums. For $n=1$, the result must reduce to $(Aa-B)^2$. This catches an indexing error that would apply fixation before evaporation.

## Termination and validation

When post-loss water first falls strictly below 0.004, all remaining suspended pigment fixes immediately. At exactly 0.004 the ordinary branch still runs. Split there and at the dry threshold. Test crossing both in one tick.

Check the separate bit patterns of $b,c$ and [developed pigment](optical-development.md) after each step. Even when real-valued $b+c$ is constant, its floating-point sum can vary and affect appearance. Use the formula as an oracle for studying error until exact replay passes.

[Optimization index](README.md) · [Validation protocol](profiling-and-validation.md)

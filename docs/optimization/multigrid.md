# Multigrid for heterogeneous diffusion

**Experimental solver.** Evaluate this as a solver or preconditioner for the [implicit subproblem](implicit-integration.md). A hierarchy used to correct a residual need not reduce the final canvas resolution.

## V-cycle

Given $A_h u_h=b_h$, perform a few relaxation passes on the fine grid. Compute residual and restrict it to a coarser grid,

$$
r_h=b_h-A_hu_h,\quad r_{2h}=Rr_h,\quad A_{2h}=RA_hP.
$$

Recursively approximate $A_{2h} e_{2h}=r_{2h}$, prolong the correction $u_h\leftarrow u_h+Pe_{2h}$ and relax again. Here $R$ aggregates residuals and $P$ interpolates corrections. For symmetric positive definite systems use compatible operators and a symmetric cycle when required by the outer solver.

With regular 2-D coarsening and bounded work per cell, one cycle visits roughly

$$
N(1+1/4+1/16+\cdots)<4N/3
$$

grid locations per equivalent pass. This estimate excludes hierarchy construction, irregular stencil growth and repeated cycles.

## Paper-specific risks

Thin dry channels can disappear under coarsening and allow water to cross a barrier. Build coarse connections from the actual face graph. Test separate islands, one-cell gaps, paper boundaries and strong directional fibres. Try line relaxation along fibres if point relaxation stalls. Never interpolate visible pigment directly from a coarse canvas.

Compare setup plus solve against the reference for short dabs and long wet pauses. Record residual reduction per millisecond, hierarchy memory, front displacement and conservation. Rebuild affected links when the active set changes. If rebuilding costs more than iteration saves, keep the local stencil.

[Optimization index](README.md) · [Validation protocol](profiling-and-validation.md)

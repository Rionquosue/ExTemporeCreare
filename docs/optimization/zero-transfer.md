# Proving when outgoing transport is zero

**Exact candidate.** Move a sufficient rejection test out of the four-direction loop in `Job::run`. The current [sender](transport-model.md) already rejects individual directions and skips water below 0.001.

## Proof

For every neighbour $j$, $\max(w_j,sB_i)\ge sB_i$. Therefore

$$
w_i\le sB_i\quad\Longrightarrow\quad H_{ij}=0\quad\forall j.
$$

If both flow components vanish, every directed push is zero. The existing early return then applies to all four directions. This also suppresses the mixing term, which needs positive head.

If momentum remains, the exact candidate directions for a retained cell are the signs of its nonzero components. With bits ordered left, right, up, down,

$$
D_i=[m_x<0]+2[m_x>0]+4[m_y<0]+8[m_y>0].
$$

Brackets denote an indicator taking 0 or 1. For $w_i\le sB_i$, at most two directions survive. For example, $(m_x,m_y)=(0.1,0)$ yields mask 2. If $w_i>sB_i$, keep all four candidates until neighbour tests exclude them.

## Experiment

1. Count eligible moving cells, retained cells, zero-flow cells and surviving directions. Include incoming rim calculations in a separate count.
2. For finite valid inputs, compute capacity in the same precision as the original. Reject retained zero-flow senders before building their full `Sender`. Use the directional mask for the rest.
3. Keep all existing paper boundary checks, incoming transfers, deferred balances, evaporation and development. Apply the same proof when considering rim senders.
4. Compare the extra test cost against avoided neighbour loads and branches on both dense wet interiors and sparse edges.

Do not reject a transfer solely because permeability is zero. Positive head can still enable pigment mixing. A returned zero vector can also have different bookkeeping from `None`. Never introduce an epsilon for momentum.

**Tests.** Cover equality at capacity, the adjacent representable floats, signed zero, diagonal momentum, a retained receiver with an active neighbour and paper edges. Compare transfer presence, direction, values and final wetting order bit for bit.

[Optimization index](README.md) · [Validation protocol](profiling-and-validation.md)

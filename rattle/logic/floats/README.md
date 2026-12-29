# RattleFloats

Floating-point values as rationals and Dedekind reals, rounding error bounds, certified reflective algebraic solvers, and a symbolic `binary64` rounding-error cancellation verifier. `RattleFloats` (and AnTT's `reals`) are already mounted in `//bazel:logic`, so any Rattle crate can import them without a custom `rattle_logic`.

## Modules

| Module | What it provides |
|---|---|
| `RattleFloats.Ieee` | Re-exports `RattleIeee` (`Float`, `binary32`, `binary64`, `add`, `sub`, `mul`, `div`, `le`, `of_bits`, `size`) |
| `RattleFloats.Value` | Exact rational value `val x : ℚ` of a finite float and `fl` rounding back to a float |
| `RattleFloats.Proofs.*` | Lemmas for float operations (`FloatOps`), rounding (`Rounding`, `RoundRat`, `Bounds`), error-free transforms (`ErrorFree`), exact integer casts (`Whole`), comparisons (`Compare`), and square roots (`Sqrt`, `Root`) |
| `RattleFloats.Solve.Rat` | Certified reflective `ring` and `lin` solvers over `ℚ` |
| `RattleFloats.Solve.Real` | Certified reflective `ring` and `lin` solvers over Dedekind reals `ℝ` |
| `RattleFloats.Tracking`, `Code`, `Tracked`, `Proofs.Tracking`, `Report` | Symbolic rounding-error cancellation & double-double verifier for straight-line `binary64` code |

## Reflective solvers (`Solve.Rat` and `Solve.Real`)

Both modules use AnTT's `reify atom` to prove polynomial identities and linear/bilinear inequalities in one step:

```antt
-- Over ℚ (from RattleFloats.Solve.Rat use alike, atom, follows, lin, multiple, ring, square, ◌&◌, ◌✕◌)
ring (reify atom) (unfold alike in tt)
lin (h & k & h ✕ k & multiple z e & square w) (reify atom) (unfold follows in tt)

-- Over ℝ (from RattleFloats.Solve.Real use ... of_≡, to_≡)
to_≡ (lin (h & of_≡ e & multiple z (of_≡ e)) (reify atom) (unfold follows in tt))
```

- `◌&◌` conjoins hypotheses, `◌✕◌` multiplies two non-negative inequalities (bilinear bounds), `multiple z e` scales an equality by a term `z`, and `square w` injects `0 ≤ w * w`.
- On `ℝ` (`Type 1`), `of_≡` and `to_≡` convert between real paths (`x ≡ y`) and `Type 0` two-sided inequalities (`BothWays`) so `reify` works in `Type 0`.

## Symbolic error tracking (`Tracking` / `Code` / `Report`)

`RattleFloats.Tracking` verifies straight-line `binary64` kernels (currently `binary64` only, not `binary32`), tracking each register as a polynomial in error atoms weighted by scale powers so earlier rounding errors can cancel (essential for FMA, `Fast2Sum`, `2Sum`, `2Prod`, and Remez polynomials):

- **Write the kernel** with CPS combinators in `RattleFloats.Code`: `lit`, `neg`, `twice`, `add`, `sub`, `mul`, `fused`, `div`, `scale`, `asked`, `add_loosely`/`mul_loosely`/`fused_loosely`, `polynomial`, `fused_polynomial`, and error-free/double-double pairs (`fast_sum`, `led_sum`, `near_sum`, `sum`, `product`, `pair_add`, `pair_mul`, `pair_div`, `pair_times`, `pair_neg`).
- **Prove finiteness and error bounds in one `refl`** via `RattleFloats.Proofs.Tracking.accurate`, given `T (accepts g atoms es code cs)` by `refl`.
- **Debug failed bounds** with `RattleFloats.Report.report` under `antt nf`, which returns `(failed_steps, atom_bit_precisions, register_poly_lengths, claim_distances_times_2_pow_80)`.

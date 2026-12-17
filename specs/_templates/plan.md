# Plan: <SPEC-ID> <標題>

> Status: in progress | Spec: [<SPEC-ID>](../<domain>/<SPEC-ID>-<slug>.md) | ADRs: none
> A plan describes **how**, and adds no requirements; new behavior means
> changing the spec first.

## Scope

Requirements covered by this plan:

| Requirement | Level | This round |
|---|---|---|
| XXX-NNN.F1 | MUST | implement |
| XXX-NNN.F2 | SHOULD | defer (rationale) |

## Hard-constraint self-check (AGENTS.md "Hard constraints")

| Clause | Answer |
|---|---|
| <charter clause 1> | |
| <charter clause 2> | |

Fill `N/A` where not applicable; never leave blank. Any "violation" requires
an ADR first (`docs/DECISIONS.md`).

## Design

- Affected modules / packages:
- Public interface or data-format changes:
- New dependencies (name, version, size impact):
- Alternatives and trade-offs (file an ADR if long-term impact):

## Test strategy

| Requirement | Test | Type |
|---|---|---|
| XXX-NNN.F1 | `xxx_nnn_f1_<behavior>` | unit / integration / e2e |

## Tasks

- [ ] T1 (XXX-NNN.F1) write the failing test
- [ ] T2 (XXX-NNN.F1) implement
- [ ] T3 write-back: spec `impl`, Status & gaps, acceptance checkboxes

## Verify

```bash
cargo test
cargo clippy -p myradio --all-targets -- -D warnings
```

## Risks

-
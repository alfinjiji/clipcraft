# ADR 0002: Exact timeline time and transactional commands

Status: accepted by owner for M1 implementation. Date: 2026-10-10.

## Context

Repeated split/trim edits and rational FPS must not drift. Media can be VFR and contain offsets. Pointer positions and browser seconds are unsuitable as the canonical edit model.

## Decision

Use integer sequence-frame boundaries at fixed rational FPS and canonical rational source seconds with BigInt internal arithmetic/string JSON serialization. Use half-open intervals, immutable transactional commands and bounded undo/redo. MVP rejects within-track overlap; overlays use multiple tracks. Linked A/V edits are atomic. Rate is 1/1 in MVP; exact positive-rate mapping is reserved for M5.

## Alternatives

Floating seconds are convenient but accumulate rounding and ambiguous boundary behavior. A global integer microsecond timeline cannot represent every fractional frame boundary exactly. Full arbitrary-time edits support audio-specialist workflows but complicate the initial UI; sample-level audio editing is deferred. Mutation-only stores make inverses/validation harder. Implicit ripple/overlap introduces destructive behavior without an agreed transition model.

## Consequences and revisit gate

Rational utilities and safe import limits add complexity; browser timestamp conversion is an explicit boundary. Frame-grid edits are predictable but do not provide subframe audio placement. Property and real-media fixture tests must prove exact semantics. Any future sequence FPS change, ripple, speed curve or transition must specify migrations and source/timing behavior before controls ship.

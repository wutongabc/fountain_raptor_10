# Changelog

All notable changes to the published `fountain_raptor_10` crate are documented here.

## [2.0.0] - Unreleased

### Breaking Changes

- Migrated the public Fountain stack to `fountain_engine` 2.0.1,
  `fountain_scheme` 2.0.0, and `fountain_utility` 2.0.0.

### Ordinary Code

- Added ordinary encoding tests and systematic/ordinary performance comparison.
- Added a shared HDPC LU cache with equivalence and concurrent-sharing tests.
- Added an end-to-end LU cache benchmark with uncached, cold, and warm cases.

### Performance

- Two 50-run measurements improved HDPC precoding by 3.1%–10.0% and total
  ordinary encoding by 1.5%–4.1%. See the README for benchmark details.

## [1.2.1] - 2026-06-16

### Changed

- Refactored shared RFC 5053 math helpers into `generator::math_util`.
- Reused precomputed Raptor-10 parameters in degree/triple generation to avoid duplicate calculations.

## [1.2.0] - 2026-06-08

### Changed

- **Dependencies** bumped to `fountain_engine` **1.3.1**, `fountain_scheme` **1.3.0**, `fountain_utility` **1.3.0**.
- Encoder/decoder examples use `Encoder::new_with_operator(&config, …)` (published `&CodeScheme` API).

### Packaging

- Crates.io tarball includes RFC 5053 **examples** (`test_raptor_10`, generator demos, `raptor_10_performance`).
- `raptor_10_performance` includes portable real-symbol benchmarks using `VecDataOperater`.

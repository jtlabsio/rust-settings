# Changelog

All notable changes to this project are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.1.0] - 2026-02-13

### Added
- Initial Rust workspace with `settings` and `settings-derive` crates.
- Core layered config pipeline (`gather`) with precedence:
  base file -> defaults -> arg override files -> env override files -> CLI args -> env vars.
- `ReadOptions` builder API for file/env/arg/default configuration.
- `#[derive(SettingsSchema)]` and `#[settings(arg = ..., env = ..., path = ...)]` field metadata support.
- YAML/JSON config loading and string conversion support for scalar and vector override types.
- Integration tests and fixtures covering core behavior and error paths.
- CI workflow for tests, coverage artifact upload, Codecov upload, and GitHub Pages coverage publishing.
- Root `Makefile`, `.gitignore`, and project README documentation.

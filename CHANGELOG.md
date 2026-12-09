# Changelog

All notable changes to Odysseus are written down here.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and Odysseus uses [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Changed

- Renamed the product from Achilles to Odysseus: repository racstan/Odysseus, app identifier `com.racstan.odysseus`, data folder `%APPDATA%\odysseus` and Hermes home `%APPDATA%\odysseus\hermes`.

### Added

- The Odysseus repository: the desktop app (Svelte UI and Tauri shell) with Hermes Agent chosen as the whole backend ([ADR 0001](docs/adr/0001-hermes-is-the-whole-backend.md)).
- Windows build in GitHub Actions.

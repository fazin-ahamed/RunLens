# Changelog

## 0.1.0

### Added

- `.runlens` archive format: gzip-compressed tar with deterministic layout
- Bundle manifest (`bundle.toml`) with version gating
- Session export: one JSON event file per stored event
- Safe import: path-traversal prevention, chain re-verification, size validation
- `ImportError` and `ExportError` typed error enums

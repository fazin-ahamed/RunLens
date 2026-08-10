# runlens-bundle

Portable `.runlens` archive format: gzip-compressed tar with a versioned
manifest, invariant hashes, and one JSON file per event.

## Format

```
bundle.toml              # versioned manifest
invariants.json          # canonical hash chain hashes
events/<event-id>.json   # one JSON Event per file
```

## Safety

- Path-traversal prevention on import
- Manifest version gating (`COMPATIBLE_VERSIONS`)
- Chain re-verification on import
- Size-mismatch detection per tar entry
- `artifacts/` entries are rejected; exporter emits no artifact files

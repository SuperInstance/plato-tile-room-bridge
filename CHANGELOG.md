# Changelog

## 0.2.0

### Fixed
- A transferred or unfed tile no longer stays in the old room's export and statistics.
- Different content under a stored id was reported as fed and dropped.
- Re-feeding a tile that a full room already holds works.
- `TileStore::insert` no longer makes two tiles with one id.

### Changed
- `unfeed_tile` takes the store.
- New results `IdConflict`, `InvalidConfidence` and `NotInStore`.

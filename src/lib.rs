//! plato-tile-room-bridge — Tile ↔ Room Bridge
//!
//! Connects the tile storage layer to the room engine.
//! Tiles flow INTO rooms (feed), rooms EMIT tiles (export).
//! Rooms track tile statistics, tiles track room membership.
//!
//! ## Why
//! Tiles and rooms are the two core abstractions in PLATO.
//! Without a bridge, they're isolated data structures.
//!
//! ## API
//! ```
//! use plato_tile_room_bridge::*;
//!
//! let mut store = TileStore::new();
//! let mut room = Room::new("r1", "Dojo", "plato");
//! let tile = StoredTile::new("t1", "What is a tile?", "A unit of knowledge.", "plato", 0.9);
//! TileRoomBridge::feed_tile(&mut store, &mut room, tile);
//! assert_eq!(TileRoomBridge::export_room_tiles(&store, &room).len(), 1);
//! ```

/// A room that holds tiles.
#[derive(Debug, Clone)]
pub struct Room {
    pub id: String,
    pub name: String,
    pub domain: String,
    pub tile_ids: Vec<String>,
    pub max_tiles: usize,
    pub created_at: u64,
}

impl Room {
    pub fn new(id: &str, name: &str, domain: &str) -> Self {
        let now = current_epoch();
        Room {
            id: id.into(),
            name: name.into(),
            domain: domain.into(),
            tile_ids: Vec::new(),
            max_tiles: 1000,
            created_at: now,
        }
    }

    pub fn with_max(mut self, max: usize) -> Self {
        self.max_tiles = max;
        self
    }

    pub fn tile_count(&self) -> usize {
        self.tile_ids.len()
    }

    pub fn is_full(&self) -> bool {
        self.tile_ids.len() >= self.max_tiles
    }

    /// Room temperature based on tile count.
    pub fn temperature(&self) -> RoomTemp {
        let count = self.tile_ids.len();
        if count < 50 {
            RoomTemp::Cold
        } else if count < 500 {
            RoomTemp::Warm
        } else if count < 1000 {
            RoomTemp::Hot
        } else {
            RoomTemp::Crystallized
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RoomTemp {
    Cold,
    Warm,
    Hot,
    Crystallized,
}

impl RoomTemp {
    pub fn as_str(&self) -> &'static str {
        match self {
            RoomTemp::Cold => "cold",
            RoomTemp::Warm => "warm",
            RoomTemp::Hot => "hot",
            RoomTemp::Crystallized => "crystallized",
        }
    }
}

/// A tile in storage.
#[derive(Debug, Clone)]
pub struct StoredTile {
    pub id: String,
    pub question: String,
    pub answer: String,
    pub domain: String,
    pub confidence: f64,
    pub room_ids: Vec<String>,
    pub created_at: u64,
}

impl StoredTile {
    pub fn new(id: &str, question: &str, answer: &str, domain: &str, confidence: f64) -> Self {
        StoredTile {
            id: id.into(),
            question: question.into(),
            answer: answer.into(),
            domain: domain.into(),
            confidence,
            room_ids: Vec::new(),
            created_at: current_epoch(),
        }
    }
}

/// Simple in-memory tile store.
pub struct TileStore {
    tiles: Vec<StoredTile>,
}

impl TileStore {
    pub fn new() -> Self {
        TileStore { tiles: Vec::new() }
    }

    /// Adds a tile. A tile with the same id is replaced, and the new one
    /// stays in the rooms that the old one was in.
    pub fn insert(&mut self, mut tile: StoredTile) -> &StoredTile {
        let at = match self.tiles.iter().position(|t| t.id == tile.id) {
            Some(at) => {
                for room in &self.tiles[at].room_ids {
                    if !tile.room_ids.contains(room) {
                        tile.room_ids.push(room.clone());
                    }
                }
                self.tiles[at] = tile;
                at
            }
            None => {
                self.tiles.push(tile);
                self.tiles.len() - 1
            }
        };
        &self.tiles[at]
    }

    pub fn get(&self, id: &str) -> Option<&StoredTile> {
        self.tiles.iter().find(|t| t.id == id)
    }

    pub fn get_mut(&mut self, id: &str) -> Option<&mut StoredTile> {
        self.tiles.iter_mut().find(|t| t.id == id)
    }

    pub fn all(&self) -> &[StoredTile] {
        &self.tiles
    }

    pub fn by_domain(&self, domain: &str) -> Vec<&StoredTile> {
        self.tiles.iter().filter(|t| t.domain == domain).collect()
    }

    pub fn by_room(&self, room_id: &str) -> Vec<&StoredTile> {
        self.tiles
            .iter()
            .filter(|t| t.room_ids.contains(&room_id.to_string()))
            .collect()
    }

    pub fn len(&self) -> usize {
        self.tiles.len()
    }
    pub fn is_empty(&self) -> bool {
        self.tiles.is_empty()
    }
}

impl Default for TileStore {
    fn default() -> Self {
        Self::new()
    }
}

/// The bridge between tiles and rooms.
pub struct TileRoomBridge;

impl TileRoomBridge {
    /// Feed a tile into a room. Updates both the room's tile list and the tile's room membership.
    /// Returns FeedResult describing what happened.
    ///
    /// Feeding a stored tile again, to the same or another room, is fine. A
    /// different tile under a stored id is refused: nothing changes.
    pub fn feed_tile(store: &mut TileStore, room: &mut Room, tile: StoredTile) -> FeedResult {
        if !tile.confidence.is_finite() {
            return FeedResult::InvalidConfidence;
        }
        let tile_id = tile.id.clone();
        let room_id = room.id.clone();

        let same = store.get(&tile_id).map(|old| {
            old.question == tile.question
                && old.answer == tile.answer
                && old.domain == tile.domain
                && old.confidence == tile.confidence
        });
        if same == Some(false) {
            return FeedResult::IdConflict;
        }
        let listed = room.tile_ids.contains(&tile_id);
        if !listed && room.is_full() {
            return FeedResult::RoomFull;
        }

        if same.is_none() {
            store.insert(tile);
        }
        if let Some(stored) = store.get_mut(&tile_id) {
            if !stored.room_ids.contains(&room_id) {
                stored.room_ids.push(room_id.clone());
            }
        }
        if !listed {
            room.tile_ids.push(tile_id.clone());
        }

        FeedResult::Fed { tile_id, room_id }
    }

    /// Export all tiles from a room.
    pub fn export_room_tiles<'a>(store: &'a TileStore, room: &Room) -> Vec<&'a StoredTile> {
        store.by_room(&room.id)
    }

    /// Transfer a tile from one room to another.
    pub fn transfer_tile(
        store: &mut TileStore,
        from: &mut Room,
        to: &mut Room,
        tile_id: &str,
    ) -> TransferResult {
        if !from.tile_ids.iter().any(|id| id == tile_id) {
            return TransferResult::NotInSource;
        }
        if to.id == from.id || to.tile_ids.iter().any(|id| id == tile_id) {
            return TransferResult::AlreadyInDest;
        }
        if to.is_full() {
            return TransferResult::DestFull;
        }
        let Some(tile) = store.get_mut(tile_id) else {
            return TransferResult::NotInStore;
        };
        tile.room_ids.retain(|id| *id != from.id);
        if !tile.room_ids.contains(&to.id) {
            tile.room_ids.push(to.id.clone());
        }

        from.tile_ids.retain(|id| id != tile_id);
        to.tile_ids.push(tile_id.to_string());
        TransferResult::Transferred
    }

    /// Remove a tile from a room (doesn't delete from store).
    pub fn unfeed_tile(store: &mut TileStore, room: &mut Room, tile_id: &str) -> bool {
        if let Some(tile) = store.get_mut(tile_id) {
            tile.room_ids.retain(|id| *id != room.id);
        }
        let before = room.tile_ids.len();
        room.tile_ids.retain(|id| id != tile_id);
        room.tile_ids.len() < before
    }

    /// Get room statistics.
    pub fn room_stats(store: &TileStore, room: &Room) -> RoomStats {
        let tiles = store.by_room(&room.id);
        // One unknown confidence makes all three figures unknown (NaN). An
        // empty room has 0.
        let known = tiles.iter().all(|t| t.confidence.is_finite());
        let figure = |value: f64| match (tiles.is_empty(), known) {
            (true, _) => 0.0,
            (false, true) => value,
            (false, false) => f64::NAN,
        };
        let count = tiles.len().max(1) as f64;
        let avg_confidence = figure(tiles.iter().map(|t| t.confidence / count).sum());
        let min_confidence = figure(tiles.iter().map(|t| t.confidence).fold(f64::MAX, f64::min));
        let max_confidence = figure(tiles.iter().map(|t| t.confidence).fold(f64::MIN, f64::max));
        let domains: std::collections::HashSet<&str> =
            tiles.iter().map(|t| t.domain.as_str()).collect();
        RoomStats {
            tile_count: tiles.len(),
            temperature: room.temperature(),
            avg_confidence,
            min_confidence,
            max_confidence,
            domain_diversity: domains.len(),
            // A room that holds nothing is full.
            capacity_fraction: if room.max_tiles == 0 {
                1.0
            } else {
                room.tile_count() as f64 / room.max_tiles as f64
            },
        }
    }
}

#[derive(Debug, Clone)]
pub enum FeedResult {
    Fed {
        tile_id: String,
        room_id: String,
    },
    RoomFull,
    /// A different tile is already stored under this id.
    IdConflict,
    /// The confidence is NaN or infinite.
    InvalidConfidence,
}

#[derive(Debug, Clone, PartialEq)]
pub enum TransferResult {
    Transferred,
    NotInSource,
    DestFull,
    AlreadyInDest,
    /// The room lists the tile but the store does not have it.
    NotInStore,
}

#[derive(Debug, Clone)]
pub struct RoomStats {
    pub tile_count: usize,
    pub temperature: RoomTemp,
    pub avg_confidence: f64,
    pub min_confidence: f64,
    pub max_confidence: f64,
    pub domain_diversity: usize,
    pub capacity_fraction: f64,
}

fn current_epoch() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_feed_tile_basic() {
        let mut store = TileStore::new();
        let mut room = Room::new("r1", "Test Room", "plato");
        let tile = StoredTile::new("t1", "Q?", "A.", "plato", 0.9);
        let result = TileRoomBridge::feed_tile(&mut store, &mut room, tile);
        match result {
            FeedResult::Fed { tile_id, room_id } => {
                assert_eq!(tile_id, "t1");
                assert_eq!(room_id, "r1");
            }
            other => panic!("expected Fed, got {other:?}"),
        }
        assert_eq!(room.tile_count(), 1);
        assert_eq!(store.len(), 1);
    }

    #[test]
    fn test_feed_existing_tile_adds_room() {
        let mut store = TileStore::new();
        let mut room1 = Room::new("r1", "Room 1", "plato");
        let mut room2 = Room::new("r2", "Room 2", "plato");

        let tile = StoredTile::new("t1", "Q?", "A.", "plato", 0.9);
        TileRoomBridge::feed_tile(&mut store, &mut room1, tile);

        // Same tile ID into different room
        let tile2 = StoredTile::new("t1", "Q?", "A.", "plato", 0.9);
        TileRoomBridge::feed_tile(&mut store, &mut room2, tile2);

        assert_eq!(store.len(), 1); // Still 1 tile
        assert_eq!(store.get("t1").unwrap().room_ids.len(), 2); // But in 2 rooms
        assert_eq!(room1.tile_count(), 1);
        assert_eq!(room2.tile_count(), 1);
    }

    #[test]
    fn test_feed_room_full() {
        let mut store = TileStore::new();
        let mut room = Room::new("r1", "Tiny", "x").with_max(1);
        TileRoomBridge::feed_tile(
            &mut store,
            &mut room,
            StoredTile::new("t1", "Q1?", "A1.", "x", 0.9),
        );
        let result = TileRoomBridge::feed_tile(
            &mut store,
            &mut room,
            StoredTile::new("t2", "Q2?", "A2.", "x", 0.9),
        );
        match result {
            FeedResult::RoomFull => {}
            other => panic!("should be full, got {other:?}"),
        }
        assert_eq!(room.tile_count(), 1);
    }

    #[test]
    fn test_export_room_tiles() {
        let mut store = TileStore::new();
        let mut room = Room::new("r1", "Room", "plato");
        TileRoomBridge::feed_tile(
            &mut store,
            &mut room,
            StoredTile::new("t1", "Q1?", "A1.", "plato", 0.9),
        );
        TileRoomBridge::feed_tile(
            &mut store,
            &mut room,
            StoredTile::new("t2", "Q2?", "A2.", "plato", 0.8),
        );

        let exported = TileRoomBridge::export_room_tiles(&store, &room);
        assert_eq!(exported.len(), 2);
    }

    #[test]
    fn test_transfer_tile() {
        let mut store = TileStore::new();
        let mut room1 = Room::new("r1", "Room 1", "a");
        let mut room2 = Room::new("r2", "Room 2", "b");
        TileRoomBridge::feed_tile(
            &mut store,
            &mut room1,
            StoredTile::new("t1", "Q?", "A.", "a", 0.9),
        );

        let result = TileRoomBridge::transfer_tile(&mut store, &mut room1, &mut room2, "t1");
        assert_eq!(result, TransferResult::Transferred);
        assert_eq!(room1.tile_count(), 0);
        assert_eq!(room2.tile_count(), 1);
        assert!(store
            .get("t1")
            .unwrap()
            .room_ids
            .contains(&"r2".to_string()));
    }

    #[test]
    fn test_transfer_not_in_source() {
        let mut store = TileStore::new();
        let mut room1 = Room::new("r1", "R1", "a");
        let mut room2 = Room::new("r2", "R2", "b");
        assert_eq!(
            TileRoomBridge::transfer_tile(&mut store, &mut room1, &mut room2, "nonexistent"),
            TransferResult::NotInSource
        );
    }

    #[test]
    fn test_transfer_dest_full() {
        let mut store = TileStore::new();
        let mut room1 = Room::new("r1", "R1", "a");
        let mut room2 = Room::new("r2", "R2", "b").with_max(0);
        TileRoomBridge::feed_tile(
            &mut store,
            &mut room1,
            StoredTile::new("t1", "Q?", "A.", "a", 0.9),
        );
        assert_eq!(
            TileRoomBridge::transfer_tile(&mut store, &mut room1, &mut room2, "t1"),
            TransferResult::DestFull
        );
    }

    #[test]
    fn test_unfeed_tile() {
        let mut store = TileStore::new();
        let mut room = Room::new("r1", "R", "a");
        TileRoomBridge::feed_tile(
            &mut store,
            &mut room,
            StoredTile::new("t1", "Q?", "A.", "a", 0.9),
        );
        assert_eq!(room.tile_count(), 1);
        let removed = TileRoomBridge::unfeed_tile(&mut store, &mut room, "t1");
        assert!(removed);
        assert_eq!(room.tile_count(), 0);
        assert_eq!(store.len(), 1); // Tile still in store
    }

    #[test]
    fn test_room_stats() {
        let mut store = TileStore::new();
        let mut room = Room::new("r1", "Stats", "plato");
        for i in 0..10 {
            TileRoomBridge::feed_tile(
                &mut store,
                &mut room,
                StoredTile::new(
                    &format!("t{}", i),
                    &format!("Q{}?", i),
                    &format!("A{}.", i),
                    "plato",
                    0.5 + (i as f64) * 0.05,
                ),
            );
        }
        let stats = TileRoomBridge::room_stats(&store, &room);
        assert_eq!(stats.tile_count, 10);
        assert_eq!(stats.temperature, RoomTemp::Cold);
        assert!(stats.avg_confidence > 0.5);
        assert!(stats.max_confidence >= stats.min_confidence);
        assert_eq!(stats.domain_diversity, 1);
    }

    #[test]
    fn test_room_temperature_transitions() {
        let mut room = Room::new("r1", "Temp", "x");
        assert_eq!(room.temperature(), RoomTemp::Cold);
        room.tile_ids = (0..50).map(|i| format!("t{}", i)).collect();
        assert_eq!(room.temperature(), RoomTemp::Warm);
        room.tile_ids = (0..500).map(|i| format!("t{}", i)).collect();
        assert_eq!(room.temperature(), RoomTemp::Hot);
        room.tile_ids = (0..1000).map(|i| format!("t{}", i)).collect();
        assert_eq!(room.temperature(), RoomTemp::Crystallized);
    }

    #[test]
    fn test_store_by_domain() {
        let mut store = TileStore::new();
        let mut room = Room::new("r1", "R", "plato");
        TileRoomBridge::feed_tile(
            &mut store,
            &mut room,
            StoredTile::new("t1", "Q?", "A.", "plato", 0.9),
        );
        TileRoomBridge::feed_tile(
            &mut store,
            &mut room,
            StoredTile::new("t2", "Q?", "A.", "flux", 0.8),
        );
        TileRoomBridge::feed_tile(
            &mut store,
            &mut room,
            StoredTile::new("t3", "Q?", "A.", "plato", 0.7),
        );
        assert_eq!(store.by_domain("plato").len(), 2);
        assert_eq!(store.by_domain("flux").len(), 1);
    }

    #[test]
    fn test_domain_diversity() {
        let mut store = TileStore::new();
        let mut room = Room::new("r1", "Diverse", "x");
        TileRoomBridge::feed_tile(
            &mut store,
            &mut room,
            StoredTile::new("t1", "Q?", "A.", "a", 0.9),
        );
        TileRoomBridge::feed_tile(
            &mut store,
            &mut room,
            StoredTile::new("t2", "Q?", "A.", "b", 0.8),
        );
        TileRoomBridge::feed_tile(
            &mut store,
            &mut room,
            StoredTile::new("t3", "Q?", "A.", "c", 0.7),
        );
        let stats = TileRoomBridge::room_stats(&store, &room);
        assert_eq!(stats.domain_diversity, 3);
    }
}

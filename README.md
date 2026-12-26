# plato-tile-room-bridge

Tiles flow into rooms, rooms emit tiles. An in-memory tile store, rooms with a
capacity, and the operations that keep the two in step: feed, transfer, unfeed,
export and statistics. Nothing is saved to disk.

## Install

```bash
cargo add plato-tile-room-bridge
```

```rust
use plato_tile_room_bridge::*;

fn main() {
    let mut store = TileStore::new();
    let mut dojo = Room::new("r1", "Dojo", "plato");
    let mut lab = Room::new("r2", "Lab", "plato").with_max(100);
    let tile = StoredTile::new("t1", "What is a tile?", "A unit of knowledge.", "plato", 0.9);

    TileRoomBridge::feed_tile(&mut store, &mut dojo, tile);
    TileRoomBridge::transfer_tile(&mut store, &mut dojo, &mut lab, "t1");
    println!("{}", TileRoomBridge::room_stats(&store, &lab).tile_count);
    TileRoomBridge::unfeed_tile(&mut store, &mut lab, "t1");
}
```

## Rules

- A tile id names one tile. Feeding different content under a stored id returns `IdConflict`.
- A confidence that is NaN or infinite is refused by `feed_tile`.
- `TileStore::insert` replaces a tile with the same id and keeps its rooms.
- Lookups are linear; this is meant for small stores.

## License

MIT

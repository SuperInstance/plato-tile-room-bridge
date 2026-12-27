use plato_tile_room_bridge::*;

fn main() {
    let mut store = TileStore::new();
    let mut dojo = Room::new("r1", "Dojo", "plato");
    let mut lab = Room::new("r2", "Lab", "plato").with_max(100);
    let tile = StoredTile::new(
        "t1",
        "What is a tile?",
        "A unit of knowledge.",
        "plato",
        0.9,
    );

    TileRoomBridge::feed_tile(&mut store, &mut dojo, tile);
    TileRoomBridge::transfer_tile(&mut store, &mut dojo, &mut lab, "t1");
    println!("{}", TileRoomBridge::room_stats(&store, &lab).tile_count);
    TileRoomBridge::unfeed_tile(&mut store, &mut lab, "t1");
}

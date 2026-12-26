use plato_tile_room_bridge::*;

fn tile(id: &str, answer: &str, confidence: f64) -> StoredTile {
    StoredTile::new(id, "q", answer, "d", confidence)
}

#[test]
fn a_transferred_tile_leaves_the_source_room() {
    let (mut s, mut a, mut b) = (
        TileStore::new(),
        Room::new("a", "A", "d"),
        Room::new("b", "B", "d"),
    );
    TileRoomBridge::feed_tile(&mut s, &mut a, tile("t", "x", 0.5));
    TileRoomBridge::transfer_tile(&mut s, &mut a, &mut b, "t");
    assert!(TileRoomBridge::export_room_tiles(&s, &a).is_empty());
    assert_eq!(TileRoomBridge::room_stats(&s, &a).tile_count, 0);
    assert_eq!(TileRoomBridge::export_room_tiles(&s, &b).len(), 1);
}

#[test]
fn an_unfed_tile_leaves_the_room_queries() {
    let (mut s, mut a) = (TileStore::new(), Room::new("a", "A", "d"));
    TileRoomBridge::feed_tile(&mut s, &mut a, tile("t", "x", 0.5));
    TileRoomBridge::unfeed_tile(&mut s, &mut a, "t");
    assert_eq!(TileRoomBridge::room_stats(&s, &a).tile_count, 0);
}

#[test]
fn a_different_tile_with_the_same_id_is_not_reported_as_fed() {
    let (mut s, mut a) = (TileStore::new(), Room::new("a", "A", "d"));
    TileRoomBridge::feed_tile(&mut s, &mut a, tile("t", "x", 0.5));
    let again = TileRoomBridge::feed_tile(&mut s, &mut a, tile("t", "y", 0.5));
    assert!(!matches!(again, FeedResult::Fed { .. }), "{again:?}");
}

#[test]
fn feeding_a_tile_that_is_already_there_works_in_a_full_room() {
    let (mut s, mut a) = (TileStore::new(), Room::new("a", "A", "d").with_max(1));
    TileRoomBridge::feed_tile(&mut s, &mut a, tile("t", "x", 0.5));
    let again = TileRoomBridge::feed_tile(&mut s, &mut a, tile("t", "x", 0.5));
    assert!(matches!(again, FeedResult::Fed { .. }), "{again:?}");
}

#[test]
fn bad_numbers_are_refused_or_reported() {
    let (mut s, mut a) = (TileStore::new(), Room::new("a", "A", "d").with_max(0));
    let fed = TileRoomBridge::feed_tile(&mut s, &mut a, tile("t", "x", f64::NAN));
    assert!(!matches!(fed, FeedResult::Fed { .. }));
    assert_eq!(TileRoomBridge::room_stats(&s, &a).capacity_fraction, 1.0);
}

#[test]
fn inserting_an_id_twice_keeps_one_tile() {
    let mut s = TileStore::new();
    s.insert(tile("t", "x", 0.5));
    s.insert(tile("t", "y", 0.5));
    assert_eq!(s.len(), 1);
    assert_eq!(s.get("t").unwrap().answer, "y");
}

/// Random operations: the rooms, the tiles' memberships and a plain model of
/// sets must always agree.
#[test]
fn random_operations_keep_both_sides_in_step() {
    use std::collections::BTreeSet;
    let mut seed = 0x9e37_79b9_7f4a_7c15u64;
    let mut rnd = move |m: u64| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed % m
    };
    for _ in 0..200 {
        let mut store = TileStore::new();
        let mut rooms: Vec<Room> = (0..3)
            .map(|i| Room::new(&format!("r{i}"), "n", "d").with_max(1 + rnd(4) as usize))
            .collect();
        let mut model = vec![BTreeSet::new(); 3];
        for _ in 0..60 {
            let id = format!("t{}", rnd(6));
            let (a, b) = (rnd(3) as usize, rnd(3) as usize);
            let room_for = |m: &BTreeSet<String>, r: &Room| m.len() < r.max_tiles;
            match rnd(3) {
                0 => {
                    TileRoomBridge::feed_tile(&mut store, &mut rooms[a], tile(&id, "x", 0.5));
                    if room_for(&model[a], &rooms[a]) {
                        model[a].insert(id);
                    }
                }
                1 => {
                    TileRoomBridge::unfeed_tile(&mut store, &mut rooms[a], &id);
                    model[a].remove(&id);
                }
                _ if a != b => {
                    let [from, to] = rooms.get_disjoint_mut([a, b]).unwrap();
                    TileRoomBridge::transfer_tile(&mut store, from, to, &id);
                    if model[a].contains(&id) && !model[b].contains(&id) && room_for(&model[b], to)
                    {
                        model[a].remove(&id);
                        model[b].insert(id);
                    }
                }
                _ => {}
            }
            for (room, want) in rooms.iter().zip(&model) {
                let listed: BTreeSet<_> = room.tile_ids.iter().cloned().collect();
                let exported: BTreeSet<_> = TileRoomBridge::export_room_tiles(&store, room)
                    .iter()
                    .map(|t| t.id.clone())
                    .collect();
                assert_eq!(&listed, want);
                assert_eq!(&exported, want);
            }
        }
    }
}

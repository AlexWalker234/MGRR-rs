//! Needs the Steam install: `cargo test -p mgrr-stage -- --ignored`.

#[test]
#[ignore]
fn pa15_ray_fight_shows_no_city_rooms() {
    let vfs = mgrr_vfs::Vfs::open_default().expect("install");
    let desc = mgrr_stage::resolve(&vfs, "pa15").expect("pa15");
    for (name, rooms) in &desc.subphase_rooms {
        println!("{name}: {rooms:?}");
    }
    let ray = desc.rooms_of("btl_ray01");
    println!("btl_ray01 shows {ray:?} of {:?}", desc.rooms);
    assert!(ray.len() < desc.rooms.len());
}

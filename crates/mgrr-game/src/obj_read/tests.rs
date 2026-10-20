use super::*;
use crate::obj_res::*;
use std::collections::HashMap;

#[derive(Default)]
struct Mock {
    files: HashMap<String, Vec<u8>>,
    no_memory: bool,
    registered: Vec<u32>,
    unregistered: Vec<u32>,
}

impl Mock {
    fn with(names: &[&str]) -> Self {
        let mut m = Mock::default();
        for n in names {
            m.files.insert(n.to_string(), n.as_bytes().to_vec());
        }
        m
    }
}

impl ReadHooks for Mock {
    fn file_size(&mut self, name: &str) -> u32 {
        self.files.get(name).map_or(0, |b| b.len() as u32)
    }
    fn alloc(&mut self, size: u32, _heap: u32) -> Option<Vec<u8>> {
        (!self.no_memory).then(|| vec![0; size as usize])
    }
    fn start_read(&mut self, buf: &mut [u8], name: &str, _p: i32) -> u32 {
        buf.copy_from_slice(&self.files[name]);
        1
    }
    fn busy(&mut self, _h: u32) -> bool {
        false
    }
    fn cancel(&mut self, _h: u32) {}
    fn exists(&mut self, name: &str) -> bool {
        self.files.contains_key(name)
    }
    fn object_registered(&mut self, oid: u32, _p: [Option<u32>; 2]) {
        self.registered.push(oid);
    }
    fn object_unregistered(&mut self, oid: u32, _p: [Option<u32>; 2]) {
        self.unregistered.push(oid);
    }
}

#[test]
fn paths_and_keys() {
    assert_eq!(object_path(0x10010, false).as_deref(), Some("pl\\pl0010.dat"));
    assert_eq!(object_path(0x2e010, true).as_deref(), Some("em\\eme010_us.dtt"));
    assert_eq!(object_path(0x1e012, false).as_deref(), Some("pl\\ple012_us.dat"));
    assert_eq!(object_path(0x1102_0abc, false).as_deref(), Some("HAKO\\em0abc.dat"));
    assert_eq!(object_path(0x1302_0abc, false), None);
    assert_eq!(key_str(&make_key("PL\\PL0010.DAT")), "pl\\pl0010.dat");
    assert!(always_loaded(0x700000) && !always_loaded(0x10010));
}

#[test]
fn object_load_and_release() {
    let mut h = Mock::with(&["pl\\pl0010.dat", "pl\\pl0010.dtt"]);
    let mut s = ObjReadSystem::new();
    assert!(s.request_object(&mut h, 0x10010));
    assert_eq!(s.works.len(), 2);
    assert!(!s.object_ready(0x10010));
    s.frame(&mut h);
    assert!(s.object_ready(0x10010) && s.object_loaded(0x10010));
    assert_eq!(h.registered, vec![0x10010]);
    let mut pair = [None; 2];
    assert!(s.object_data(0x10010, &mut pair));
    assert_eq!(s.pair_data(pair).slots[1], Some(&b"pl\\pl0010.dtt"[..]));
    assert_eq!(s.registry.find("pl/pl0010.dat", |id| s.file_data(id)), Some(&b"pl\\pl0010.dat"[..]));
    // A second request only adds references; the use count keeps it loaded.
    assert!(s.request_object(&mut h, 0x10010));
    assert_eq!(s.works[0].refs, 2);
    s.use_object(0x10010);
    s.release_object(0x10010);
    s.release_object(0x10010);
    s.frame(&mut h);
    assert_eq!(s.works[0].state, st::LOADED);
    s.unuse_object(0x10010);
    s.frame(&mut h);
    assert!(s.works.is_empty() && s.objects.is_empty());
    assert_eq!(h.unregistered, vec![0x10010]);
    assert!(s.registry.entries.is_empty());
}

#[test]
fn missing_second_and_missing_main() {
    let mut h = Mock::with(&["em\\em0010.dat"]);
    let mut s = ObjReadSystem::new();
    s.request_object(&mut h, 0x20010);
    assert_eq!(s.objects[0].flags & ow::NO_SECOND, ow::NO_SECOND);
    s.frame(&mut h);
    assert!(s.object_loaded(0x20010));
    s.request_object(&mut h, 0x20020);
    s.frame(&mut h);
    let i = s.find_by_key(&make_key("em\\em0020.dat")).unwrap();
    assert_eq!(s.works[i].state, st::FAILED);
    assert!(!s.object_loaded(0x20020));
}

#[test]
fn watchdog_evicts_idle_work() {
    let mut h = Mock::with(&["pl\\pl0010.dat", "em\\em0010.dat"]);
    let mut s = ObjReadSystem::new();
    s.request_object(&mut h, 0x10010);
    s.frame(&mut h);
    h.no_memory = true;
    s.request_object(&mut h, 0x20010);
    s.set_mask(1);
    for _ in 0..91 {
        s.frame(&mut h);
    }
    assert!(s.stall_logged);
    let i = s.find_by_key(&make_key("pl\\pl0010.dat")).unwrap();
    // Evicted: dropped and back to allocating.
    assert_eq!(s.works[i].state, st::ALLOCATE);
    assert!(s.works[i].data.is_none());
    s.clear_mask(1);
    s.frame(&mut h);
    assert_eq!(s.works[i].flags & fw::EVICT, 0);
}

#[test]
fn request_res_rolls_back() {
    let mut h = Mock::with(&["em\\em0010.dat", "em\\eme010_us.dat"]);
    let mut s = ObjReadSystem::new();
    let deps = |_: u32, _: u32| Some(vec![0x10010, 0]);
    // The dependency's file is missing but its work is created: the request
    // itself succeeds (0x00E9EEB0 is true whenever the work exists).
    assert!(request_object_res(&mut s, &mut h, &deps, 0x20010, 0));
    assert_eq!(s.objects.len(), 3);
    for _ in 0..3 {
        s.frame(&mut h);
    }
    assert!(!object_res_loaded(&s, &mut h, &deps, 0x20010, 0));
    assert!(object_res_ready(&s, &mut h, &deps, 0x20010, 0));
    release_object_res(&mut s, &mut h, &deps, 0x20010, 0);
    s.frame(&mut h);
    assert!(s.works.is_empty());
    let mut pair = [Some(1), None];
    assert!(!object_present(&s, 0x700000, &mut pair) && pair == [None, None]);
}

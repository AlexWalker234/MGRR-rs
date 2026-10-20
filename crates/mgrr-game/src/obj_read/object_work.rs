//! Object works (`ObjReadSystem::Work`): one per object id, holding the file
//! works of its `.dat` and `.dtt` (`0x00E9C520`–`0x00E9FAC0`).

use super::*;
use crate::obj_id::{category_table, id_to_name};
use crate::obj_res::object_path;
use mgrr_formats::dat_query::DatPair;

impl ObjReadSystem {
    fn obj_index(&self, oid: u32) -> Option<usize> {
        self.objects.iter().position(|o| o.obj_id == oid)
    }

    /// The flags an object needs before its pair counts as in.
    fn needed(&self, o: usize) -> u32 {
        let f = self.objects[o].flags;
        if f & ow::TWO_FILES != 0 {
            ow::MAIN_LOADED | ow::SECOND_LOADED
        } else {
            if f & ow::NO_SECOND == 0 {
                log::debug!("ObjReadSystem: object {:#x} without file flags", self.objects[o].obj_id);
            }
            ow::MAIN_LOADED
        }
    }

    /// Original: 0x00E9CDC0 (register the pair with the resource system once
    /// every needed file is in; warns when already registered).
    fn register_object(&mut self, h: &mut dyn ReadHooks, o: usize) {
        let need = self.needed(o);
        let ob = &mut self.objects[o];
        if ob.flags & need != need {
            return;
        }
        if ob.flags & ow::REGISTERED != 0 {
            log::debug!("ObjReadSystem: object {:#x} registered twice", ob.obj_id);
        }
        ob.flags |= ow::REGISTERED;
        h.object_registered(ob.obj_id, ob.pair);
    }

    /// Original: 0x00E9C520 (unregister the pair; warns when it was not).
    fn unregister_object(&mut self, h: &mut dyn ReadHooks, o: usize) {
        let need = self.needed(o);
        let ob = &mut self.objects[o];
        if ob.flags & need != need {
            return;
        }
        if ob.flags & ow::REGISTERED == 0 {
            log::debug!("ObjReadSystem: object {:#x} not registered", ob.obj_id);
        }
        h.object_unregistered(ob.obj_id, ob.pair);
        ob.flags &= !ow::REGISTERED;
    }

    /// Original: 0x00E9D3C0 (`ObjReadSystem::Work` slot 1: a file is loaded;
    /// keep it in the pair slot of its handle and register).
    pub(super) fn object_file_loaded(&mut self, h: &mut dyn ReadHooks, oid: u32, ev: &FileEvent) {
        let Some(o) = self.obj_index(oid) else { return };
        let ob = &mut self.objects[o];
        let slot = if ev.id == ob.main {
            Some((0, ow::MAIN_LOADED))
        } else if ev.id == ob.second {
            Some((1, ow::SECOND_LOADED))
        } else {
            None
        };
        match slot {
            Some((s, bit)) => {
                ob.flags |= bit;
                ob.pair[s] = ev.has_data.then_some(ev.id);
                ob.sizes[s] = ev.size;
            }
            None => log::debug!("ObjReadSystem: unknown file for object {oid:#x}"),
        }
        self.register_object(h, o);
    }

    /// Original: 0x00E9CE80 (slot 2: a file was released; unregister and
    /// clear its pair slot).
    pub(super) fn object_file_released(&mut self, h: &mut dyn ReadHooks, oid: u32, ev: &FileEvent) {
        let Some(o) = self.obj_index(oid) else { return };
        self.unregister_object(h, o);
        let ob = &mut self.objects[o];
        if ev.id == ob.main {
            ob.flags &= !ow::MAIN_LOADED;
            ob.pair[0] = None;
            ob.sizes[0] = 0;
        } else if ev.id == ob.second {
            ob.flags &= !ow::SECOND_LOADED;
            ob.pair[1] = None;
            ob.sizes[1] = 0;
        } else {
            log::debug!("ObjReadSystem: unknown file for object {oid:#x}");
        }
    }

    /// Original: 0x00E9C5E0 (slot 3: a file was deleted; forget its handle and
    /// delete the object work once both are gone).
    pub(super) fn object_file_deleted(&mut self, h: &mut dyn ReadHooks, oid: u32, ev: &FileEvent) {
        let Some(o) = self.obj_index(oid) else { return };
        let ob = &mut self.objects[o];
        if ev.id == ob.main {
            ob.main = 0;
        } else if ev.id == ob.second {
            ob.second = 0;
        } else {
            log::debug!("ObjReadSystem: unknown file for object {oid:#x}");
        }
        if ob.main == 0 && ob.second == 0 {
            self.delete_object(h, o);
        }
    }

    /// Original: 0x00E9DA20 (`ObjReadSystem::Work` destructor: unregister and
    /// stop listening to both files) with 0x00E9FAC0 (the deleting form: the
    /// work leaves the pool).
    pub fn delete_object(&mut self, h: &mut dyn ReadHooks, o: usize) {
        self.unregister_object(h, o);
        let (oid, main, second) = (self.objects[o].obj_id, self.objects[o].main, self.objects[o].second);
        let me = Listener::Object(oid);
        let mut stop = false;
        for id in [main, second] {
            if stop || id == 0 {
                continue;
            }
            if let Some(i) = self.find_by_id(id) {
                if self.works[i].listener == me {
                    self.works[i].listener = Listener::None;
                } else {
                    log::debug!("ObjReadSystem: listener mismatch");
                    // The exe returns after a mismatch on the second file only.
                    stop = id == second;
                }
            }
        }
        self.objects.remove(o);
    }

    /// Original: 0x00E9DAA0 (release an object's main file and, with two
    /// files, its second file).
    fn release_object_files(&mut self, o: usize) {
        let (main, second, flags) = (self.objects[o].main, self.objects[o].second, self.objects[o].flags);
        if main != 0 {
            if let Some(i) = self.find_by_id(main) {
                let w = &mut self.works[i];
                if w.refs < 1 {
                    log::debug!("ObjReadSystem: {} released too often", w.name());
                } else {
                    w.refs -= 1;
                }
            }
        }
        if flags & ow::TWO_FILES != 0 {
            self.drop_ref(second);
        }
    }

    /// Original: 0x00E9D2C0 (an object work is ready: its main file is not
    /// loading and, with two files, its second file neither).
    fn object_work_ready(&self, o: usize) -> bool {
        let ob = &self.objects[o];
        if ob.main != 0 && !self.not_loading(ob.main) {
            return false;
        }
        ob.flags & ow::TWO_FILES == 0 || self.not_loading(ob.second)
    }

    /// Original: 0x00E9E780 (release the files of an object id).
    pub fn release_object(&mut self, oid: u32) {
        if let Some(o) = self.obj_index(oid) {
            self.release_object_files(o);
        }
    }

    /// Original: 0x00E9E7C0 (object ready; an unknown id counts as ready).
    pub fn object_ready(&self, oid: u32) -> bool {
        self.obj_index(oid).is_none_or(|o| self.object_work_ready(o))
    }

    fn pair_in(&self, o: usize) -> bool {
        let f = self.objects[o].flags;
        f & ow::MAIN_LOADED != 0 && (f & ow::TWO_FILES == 0 || f & ow::SECOND_LOADED != 0)
    }

    /// Original: 0x00E9E810 (object loaded: main file in, and the second one
    /// too when it has one).
    pub fn object_loaded(&self, oid: u32) -> bool {
        self.obj_index(oid).is_some_and(|o| self.pair_in(o))
    }

    /// Original: 0x00E9E8F0 (the data pair of a loaded object). An unknown id
    /// clears `out`; a known but unloaded one leaves it as it was.
    pub fn object_data(&self, oid: u32, out: &mut [Option<u32>; 2]) -> bool {
        let Some(o) = self.obj_index(oid) else {
            *out = [None; 2];
            return false;
        };
        if !self.pair_in(o) {
            return false;
        }
        *out = self.objects[o].pair;
        true
    }

    /// The pair of file ids as DAT slices.
    pub fn pair_data(&self, pair: [Option<u32>; 2]) -> DatPair<'_> {
        DatPair::new(pair[0].and_then(|id| self.file_data(id)), pair[1].and_then(|id| self.file_data(id)))
    }

    /// Original: 0x00E9E9D0 (add a second reference to an object's files).
    pub fn use_object(&mut self, oid: u32) {
        let Some(o) = self.obj_index(oid) else {
            log::debug!("ObjReadSystem: use of unknown object {}", id_to_name(oid, false).0);
            return;
        };
        let ob = self.objects[o].clone();
        self.add_ref2(ob.main);
        if ob.flags & ow::TWO_FILES != 0 {
            self.add_ref2(ob.second);
        }
    }

    /// Original: 0x00E9EA80 (drop a second reference of an object's files).
    pub fn unuse_object(&mut self, oid: u32) {
        let Some(o) = self.obj_index(oid) else {
            log::debug!("ObjReadSystem: unuse of unknown object {}", id_to_name(oid, false).0);
            return;
        };
        let ob = self.objects[o].clone();
        self.drop_ref2(ob.main);
        if ob.flags & ow::TWO_FILES != 0 {
            self.drop_ref2(ob.second);
        }
    }

    /// Original: 0x00E9EB50 (find or create the object work of an id).
    fn find_or_create_object(&mut self, oid: u32) -> Option<usize> {
        if let Some(o) = self.obj_index(oid) {
            return Some(o);
        }
        if self.objects.len() >= OBJECT_WORK_CAP {
            log::debug!("ObjReadSystem: no object work left");
            return None;
        }
        let mut ob = ObjectWork::new();
        ob.obj_id = oid;
        self.objects.push(ob);
        Some(self.objects.len() - 1)
    }

    /// Original: 0x00E9EBB0 (request an object's files: the main `.dat`
    /// (kind 3, archive `0x009327D0(id, 0)`) or a new reference to it, then,
    /// unless the second file is known to be missing, its `.dtt` when it
    /// exists (archive `0x009327D0(id, 1)`). A failed second request drops
    /// the main file again.
    fn request_object_files(&mut self, h: &mut dyn ReadHooks, o: usize) {
        let oid = self.objects[o].obj_id;
        let me = Listener::Object(oid);
        if self.objects[o].main == 0 {
            let Some(name) = object_path(oid, false) else {
                log::debug!("ObjReadSystem: no file name for {oid:#x}");
                return;
            };
            let (archive, flag) = category_table(oid, false);
            let id = self.request_ref(3, &name, archive, flag, me);
            self.objects[o].main = id;
            if id == 0 {
                return;
            }
        } else {
            let main = self.objects[o].main;
            if !self.add_ref(main) {
                log::debug!("ObjReadSystem: object {oid:#x} lost its file");
            }
        }
        if self.objects[o].flags & ow::NO_SECOND != 0 {
            return;
        }
        if self.objects[o].second != 0 {
            let second = self.objects[o].second;
            self.add_ref(second);
            return;
        }
        let Some(name) = object_path(oid, true) else {
            log::debug!("ObjReadSystem: no file name for {oid:#x}");
            return;
        };
        if !h.exists(&name) {
            self.objects[o].flags |= ow::NO_SECOND;
            return;
        }
        self.objects[o].flags |= ow::TWO_FILES;
        let (archive, flag) = category_table(oid, true);
        let id = self.request_ref(3, &name, archive, flag, me);
        self.objects[o].second = id;
        if id != 0 {
            return;
        }
        let main = self.objects[o].main;
        self.clear_listener(main, me);
        self.drop_ref(main);
        self.objects[o].main = 0;
    }

    /// Original: 0x00E9EEB0 (find or create the object work of an id and
    /// request its files; true whenever the work exists).
    pub fn request_object(&mut self, h: &mut dyn ReadHooks, oid: u32) -> bool {
        let Some(o) = self.find_or_create_object(oid) else { return false };
        self.request_object_files(h, o);
        true
    }

    /// Original: 0x00E9E750 with 0x00E9FA60 (delete every object work).
    pub fn delete_all_objects(&mut self, h: &mut dyn ReadHooks) {
        while !self.objects.is_empty() {
            self.delete_object(h, 0);
        }
    }
}

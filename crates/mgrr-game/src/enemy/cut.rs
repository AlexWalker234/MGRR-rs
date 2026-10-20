//! Cutting a soldier (Blade Mode) and the Zandatsu target.
//!
//! The exe cuts skinned characters with its `MeshCut_*` / `ModelCutCtrl`
//! (`0x00977DD0`, `0x00A1BAF0`) using the body's `CutInfo.bxm` regions; the
//! halves become debris actors (`BehaviorDebrisEmActor`). Here (DEVIATION) the
//! body is skinned on the CPU at its current pose into one `mgrr_cut` mesh,
//! sliced by the cut plane, and the halves become the same Rapier pieces as
//! cut objects (`blade::pieces`), drawn with the soldier's own materials and
//! its `css00` cut-surface material on the cut faces.
//!
//! Zandatsu (`ZangekiDatsu*`, the `DatsuTargetCreateSlot` of the Zangeki
//! states): a Blade Mode cut through a Zandatsu-able soldier that passes
//! within 0.1 m of its datsu target's bone creates the "gut" object `et0501`
//! there (`0x00C5F540`, test `0x00C51ED0`; `docs/combat.md` "Spine").

use crate::blade::objects::{CutModel, DamageInfo};
use crate::render::material::D3dMaterial;
use crate::render::model::GameModel;
use bevy::prelude::*;
use mgrr_cut::{CutMesh, Vertex};
use mgrr_formats::wmb::Wmb;
use std::sync::Arc;

/// What a soldier body is cut from: the WMB, its drawn batches, materials.
pub struct CutSource {
    pub name: String,
    pub wmb: Arc<Wmb>,
    /// (batch, bone set, material, mesh name).
    pub draws: Vec<(usize, Option<usize>, u32, String)>,
    pub materials: Vec<Handle<D3dMaterial>>,
    pub css: Option<usize>,
    /// The body's cut regions (`enemy::cutinfo`).
    pub cut_info: Option<Arc<super::cutinfo::CutInfo>>,
}

impl CutSource {
    pub fn new(wmb: &Wmb, model: &GameModel, name: String) -> CutSource {
        let mut draws = Vec::new();
        for d in &model.draws {
            if !d.visible || d.batch_group != 0 {
                continue;
            }
            let mesh = model.mesh_names.get(d.mesh_index).cloned().unwrap_or_default();
            let bone_set = wmb.batch_data[0].iter().find(|b| b.batch as usize == d.batch && b.mesh as usize == d.mesh_index).and_then(|b| (b.bone_set != 0xFFFF).then_some(b.bone_set as usize));
            draws.push((d.batch, bone_set, d.material as u32, mesh));
        }
        CutSource { name, wmb: Arc::new(wmb.clone()), draws, materials: model.materials.clone(), css: mgrr_cut::wmb::cut_surface_material(wmb), cut_info: None }
    }

    /// The body at a pose (`world` = the skeleton's model-space bone
    /// matrices) as one cut mesh in model space; only meshes `visible` keeps.
    pub fn bake(&self, world: &[Mat4], visible: impl Fn(&str) -> bool) -> CutMesh {
        self.bake_with_bind(world, visible).0
    }

    /// As `bake`, with each vertex's bind-pose position (model space).
    pub fn bake_with_bind(&self, world: &[Mat4], visible: impl Fn(&str) -> bool) -> (CutMesh, Vec<Vec3>) {
        let wmb = &self.wmb;
        let mut bind = Vec::new();
        let skin: Vec<Mat4> = wmb.bones.iter().enumerate().map(|(i, b)| world.get(i).copied().unwrap_or(Mat4::IDENTITY) * Mat4::from_translation(-Vec3::from(b.world_position))).collect();
        let mut mesh = CutMesh::default();
        for (batch, bone_set, material, name) in &self.draws {
            if !visible(name) {
                continue;
            }
            let Some(b) = wmb.batches.get(*batch) else { continue };
            let (Some(verts), Some(idx)) = (wmb.batch_vertices(b), wmb.batch_indices(b)) else { continue };
            let base = mesh.vertices.len() as u32;
            let set = bone_set.and_then(|s| wmb.bone_sets.get(s));
            bind.extend(verts.iter().map(|v| Vec3::from(v.position)));
            mesh.vertices.extend(verts.iter().map(|v| {
                let m = match set {
                    Some(set) => {
                        let mut acc = Mat4::ZERO;
                        let mut wsum = 0.0;
                        for k in 0..4 {
                            let w = v.bone_weights[k];
                            if w <= 0.0 {
                                continue;
                            }
                            let li = set.get(v.bone_indices[k] as usize).copied().unwrap_or(0) as usize;
                            acc += skin.get(li).copied().unwrap_or(Mat4::IDENTITY) * w;
                            wsum += w;
                        }
                        if wsum > 0.0 {
                            acc * (1.0 / wsum)
                        } else {
                            Mat4::IDENTITY
                        }
                    }
                    None => Mat4::IDENTITY,
                };
                let n = m.transform_vector3(Vec3::from(v.normal)).normalize_or_zero();
                let t = m.transform_vector3(Vec3::new(v.tangent[0], v.tangent[1], v.tangent[2])).normalize_or_zero();
                Vertex {
                    position: m.transform_point3(Vec3::from(v.position)),
                    normal: n,
                    tangent: Vec4::new(t.x, t.y, t.z, v.tangent[3]),
                    uv0: Vec2::from(v.uv),
                    uv1: Vec2::from(v.uv2),
                    color: Vec4::new(v.color[0] as f32, v.color[1] as f32, v.color[2] as f32, v.color[3] as f32) / 255.0,
                    bones: v.bone_indices,
                    weights: v.bone_weights.map(|w| (w * 255.0).round() as u8),
                }
            }));
            let n = verts.len() as u32;
            let s = mesh.surface_mut(*material);
            let (tris, _) = idx.as_chunks::<3>();
            for t in tris {
                if t.iter().all(|&i| i < n) {
                    s.indices.extend(t.iter().map(|&i| base + i));
                }
            }
        }
        (mesh, bind)
    }

    /// A `CutModel` for the pieces (the soldier's materials, its `css`).
    pub fn cut_model(&self, mesh: CutMesh) -> Arc<CutModel> {
        Arc::new(CutModel { id: self.name.clone(), mesh, materials: self.materials.clone(), css: self.css, damage: DamageInfo::default(), ..Default::default() })
    }
}

/// An exposed spine (the Zandatsu target): the "gut" object `BehaviorDatsu`
/// (`docs/combat.md` "Spine").
#[derive(Component, Debug, Clone)]
pub struct Spine {
    /// World position of its centre (bone 0), for the Zandatsu reach.
    pub position: Vec3,
    /// `+0x874` state: 0 appearing (120 frames at the world rate), 1 waiting
    /// for the Zandatsu, 2 dropped (falling), 3 resting (removed soon).
    pub state: u8,
    /// Frames left in the state (world rate).
    pub timer: f32,
    /// In Raiden's right hand (the Zandatsu, `SPINE_HAND_BONE`).
    pub grabbed: bool,
    /// The cut piece it rides on (the half that holds the target bone,
    /// `0x00AE11F0`) and its transform relative to that piece.
    pub follow: Option<(Entity, Mat4)>,
    /// Fall speed once dropped (m/s).
    pub fall: f32,
    /// The appear motion (`0001` at 2×) then the held one.
    pub anim: mgrr_anim::AnimPlayer,
    /// The gut's object id (`0x40501` gut / `0x40520` mechanical): its own
    /// effect pack.
    pub object: u32,
    /// Its own effect (`0x00AE2430`: EST 0 of its pack for the blue kind —
    /// the blue drips, glows and droplets on its bones) is playing.
    pub fx_on: bool,
    /// Dropped: a rigid body in the piece world (`0x00AE1C40` state 2).
    pub body: Option<rapier3d::prelude::RigidBodyHandle>,
    /// Where it was dropped (`+0x950`, the settle test of `0x00AE1C40`).
    pub drop_from: Vec3,
    /// The `BehaviorDatsu` fields the ported updates drive
    /// (`blade::datsu_live`).
    pub gut: crate::blade::datsu_gut_ops::GutObj,
    /// Slot 0's playback rate (`0x00A96030`), as the updates last set it.
    pub motion_rate: f32,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A soldier baked at its bind pose keeps the bind positions.
    #[test]
    #[ignore]
    fn bakes_bind_pose() {
        let vfs = mgrr_vfs::Vfs::open_default().expect("MGR:R install not found (set MGRR_GAME_DIR)");
        let files = mgrr_vfs::object::ObjectFiles::load(&vfs, "em/em0142.dat").unwrap();
        let (wmb, _) = files.model().unwrap();
        let skel = mgrr_anim::Skeleton::from_wmb(&wmb);
        let mut world = Vec::new();
        skel.world_matrices(&skel.bind_pose(), &mut world);
        let model = GameModel::default();
        let mut src = CutSource { name: "em0142".into(), wmb: Arc::new(wmb.clone()), draws: Vec::new(), materials: model.materials.clone(), css: None, cut_info: None };
        for (bi, bd) in wmb.batch_data[0].iter().enumerate() {
            let _ = bi;
            src.draws.push((bd.batch as usize, (bd.bone_set != 0xFFFF).then_some(bd.bone_set as usize), bd.material as u32, wmb.meshes[bd.mesh as usize].name.clone()));
        }
        let mesh = src.bake(&world, |n| n == "body");
        let (lo, hi) = mesh.bounds().unwrap();
        // Standing ~1.9 m tall around the origin.
        assert!(lo.y > -0.2 && hi.y > 1.5 && hi.y < 2.2, "{lo:?} {hi:?}");
    }

    /// `em0142`'s `CutInfo` against its bind pose: a plane through the
    /// right forearm takes the forearm (kind 7), one through the chest kills
    /// (a death kind for the main piece), one through the right shin takes
    /// the lower leg (kind 9).
    #[test]
    #[ignore]
    fn cutinfo_judges_bind_pose_cuts() {
        use crate::enemy::cutinfo::*;
        let vfs = mgrr_vfs::Vfs::open_default().expect("MGR:R install not found (set MGRR_GAME_DIR)");
        let files = mgrr_vfs::object::ObjectFiles::load(&vfs, "em/em0142.dat").unwrap();
        let dat = mgrr_formats::dat::Dat::parse(&files.dat).unwrap();
        let info = CutInfo::parse(dat.get("CutInfo.bxm").unwrap()).unwrap();
        assert_eq!(info.boxes.len(), 40);
        let (wmb, _) = files.model().unwrap();
        let skel = mgrr_anim::Skeleton::from_wmb(&wmb);
        let mut world = Vec::new();
        skel.world_matrices(&skel.bind_pose(), &mut world);
        let model = GameModel::default();
        let mut src = CutSource { name: "em0142".into(), wmb: Arc::new(wmb.clone()), draws: Vec::new(), materials: model.materials.clone(), css: None, cut_info: None };
        for bd in wmb.batch_data[0].iter() {
            src.draws.push((bd.batch as usize, (bd.bone_set != 0xFFFF).then_some(bd.bone_set as usize), bd.material as u32, wmb.meshes[bd.mesh as usize].name.clone()));
        }
        let (mesh, bind) = src.bake_with_bind(&world, |n| crate::enemy::soldier_mesh_visible(n, true));
        let masks: Vec<u64> = bind.iter().map(|p| info.mask_of(*p)).collect();
        let ctx = EvalContext { kind_4d: true, ..Default::default() };
        let judge = |normal: Vec3, d: f32| {
            let above: Vec<bool> = mesh.vertices.iter().map(|v| v.position.dot(normal) - d >= 0.0).collect();
            let states = BoxStates::whole(&info).split(&masks, &above);
            let evals = [evaluate(&states[0], &ctx), evaluate(&states[1], &ctx)];
            let m = main_piece(&evals, &states).expect("a body piece");
            (evals[m], lost_segments(&states[m]))
        };
        // Right forearm (x -0.44 .. -0.74): the main piece is the +x side.
        let (e, lost) = judge(Vec3::X, -0.6);
        assert_eq!((e.class, e.kind), (PieceClass::Body, 7), "{e:?}");
        assert_eq!(lost, vec!["R_arm_B"]);
        // Through the chest.
        let (e, _) = judge(Vec3::Y, 1.3);
        assert_eq!(reaction(e.kind), CutReaction::Death, "{e:?}");
        // Right shin (y 0.105 .. 0.555, x < 0): a plane across it at 0.3 m.
        let (e, lost) = judge(Vec3::Y, 0.3);
        assert!(matches!(e.kind, 4 | 5 | 8 | 9), "{e:?} {lost:?}");
    }
}

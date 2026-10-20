# Engine: Physics wrappers -- partial rows

Ported in `crates/mgrr-game/src/{char_control,body_user_data,body_bounds,thrown_object,hit_shape_bodies}.rs`.

| Address | What is missing |
|---|---|
| 0x008E6D00 | CharacterControl reset: ported, but the owner rotation composition (RotZ +0x98, RotY +0x94, RotX +0x90, each only when non-zero, then times owner+0xB0) has a garbled multiply order in the decompile; the port takes the composed matrix from the caller. Re-check the order with the x87 tracer. |
| 0x008E8420, 0x008F4760, 0x008F4FE0, 0x008F5990, 0x008F5CD0, 0x008F6410 | Read but not ported: large Havok-construction bodies (world add / cinfo setup), middleware heavy; they need a pass that separates the wrapper logic from the hk* calls. |

Batch 13: the former `documented` rows are ported in `char_control_queries.rs` and `rigid_body_collision.rs`; `0x008F0EA0` / `0x008F0F00` (Havok world step) are `replaced`. `0x008F01E0` sets user data slot 0x1F (word 0x21) to a float argument (earlier note "layer 0x1F" was wrong); `0x008F18C0` ORs word 2.

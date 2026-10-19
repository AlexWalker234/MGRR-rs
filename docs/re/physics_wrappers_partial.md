# Engine: Physics wrappers -- partial rows

Ported in `crates/mgrr-game/src/{char_control,body_user_data,body_bounds,thrown_object,hit_shape_bodies}.rs`.

| Address | What is missing |
|---|---|
| 0x008E6D00 | CharacterControl reset: ported, but the owner rotation composition (RotZ +0x98, RotY +0x94, RotX +0x90, each only when non-zero, then times owner+0xB0) has a garbled multiply order in the decompile; the port takes the composed matrix from the caller. Re-check the order with the x87 tracer. |
| 0x008E8420, 0x008F4760, 0x008F4FE0, 0x008F5990, 0x008F5CD0, 0x008F6410 | Read but not ported: large Havok-construction bodies (world add / cinfo setup), middleware heavy; they need a pass that separates the wrapper logic from the hk* calls. |

Rows left `documented`: 0x008E29C0, the 0x008EAC10..0x008EC660 group, the 0x008ED304..0x008ED654 thunks, the 0x008F01E0..0x008F18C0 iterators, and the 0x008F0EA0..0x008F7700 rows not listed above.

# R-00's level: decompile-first notes (enemies agent)

Owner direction (2026-10-07): read every R-00 function before porting more. This page
holds the rest of R-00's level outside Raiden / Blade Mode: the `0x00400000`–`0x00600000`
range (Sam `Em0020`, RAY's roof `Em020a`, R-00's objects `Ba*` / `Bm*`), `0x00B20000`–
`0x00B80000` (`Em0010` soldiers, `Em0030` Gekko, the soldier's weapons, debris and the
start of RAY's code), and `0x00C20000`–`0x00DA0000` (game work, phases and their
scripts, triggers, HUD / UI parts, collision shapes). The `0x005D`–`0x005F` cutter /
debris range is the RAY agent's.

Every row is a function marked `documented` (or `not R-00` / `middleware`) in
`r00_functions.tsv`. "vt+0xNN" is the vtable slot the catalogue (`C:`) found it in;
sizes are bytes. Descriptions are behaviour, constants and fields, never code. Rows of
tiny functions (≤ 10 bytes) were described from their instructions
(`tools/re/stubnotes.py`); everything else was read in batched `K:` decompiles.

### Small functions: CardboardSlashSlot

| Address | Name | Bytes | Owner (vtable slot) | What it does | Status |
|---|---|---|---|---|---|
| `0x00B2F240` | CardboardSlashSlot vt+0x10 | 1 | CardboardSlashSlot[10] | empty virtual: does nothing | documented |

### Small functions: Collision

| Address | Name | Bytes | Owner (vtable slot) | What it does | Status |
|---|---|---|---|---|---|
| `0x00D77290` | Collision vt+0x14 | 1 | Collision[14] | empty virtual: does nothing | documented |
| `0x00D7C2A0` | Collision vt+0x0 | 6 | Collision[0] | returns the constant pointer `0x01DC52F0` (type / name data) | documented |

### Small functions: CollisionAttackData

| Address | Name | Bytes | Owner (vtable slot) | What it does | Status |
|---|---|---|---|---|---|
| `0x00D73050` | CollisionAttackData vt+0x0 | 6 | CollisionAttackData[0] | returns the constant pointer `0x01DC526C` (type / name data) | documented |

### Small functions: CollisionAttackDataProxy

| Address | Name | Bytes | Owner (vtable slot) | What it does | Status |
|---|---|---|---|---|---|
| `0x00D730E0` | CollisionAttackDataProxy vt+0x0 | 6 | CollisionAttackDataProxy[0] | returns the constant pointer `0x01DC5268` (type / name data) | documented |

### Small functions: CollisionBox

| Address | Name | Bytes | Owner (vtable slot) | What it does | Status |
|---|---|---|---|---|---|
| `0x00D7D230` | CollisionBox vt+0x0 | 6 | CollisionBox[0] | returns the constant pointer `0x01DC5318` (type / name data) | documented |

### Small functions: CollisionCapsule

| Address | Name | Bytes | Owner (vtable slot) | What it does | Status |
|---|---|---|---|---|---|
| `0x00D7D040` | CollisionCapsule vt+0x0 | 6 | CollisionCapsule[0] | returns the constant pointer `0x01DC5310` (type / name data) | documented |
| `0x00D7D050` | CollisionCapsule vt+0x24 | 1 | CollisionCapsule[24] | empty virtual: does nothing | documented |

### Small functions: CollisionCylinder

| Address | Name | Bytes | Owner (vtable slot) | What it does | Status |
|---|---|---|---|---|---|
| `0x00D7D320` | CollisionCylinder vt+0x0 | 6 | CollisionCylinder[0] | returns the constant pointer `0x01DC531C` (type / name data) | documented |
| `0x00D7D330` | CollisionCylinder vt+0x24 | 1 | CollisionCylinder[24] | empty virtual: does nothing | documented |

### Small functions: CollisionImpactWave

| Address | Name | Bytes | Owner (vtable slot) | What it does | Status |
|---|---|---|---|---|---|
| `0x00D77570` | CollisionImpactWave vt+0x1c | 7 | CollisionImpactWave[1c] | getter: returns the float `+0x53c` | documented |
| `0x00D7D420` | CollisionImpactWave vt+0x0 | 6 | CollisionImpactWave[0] | returns the constant pointer `0x01DC5320` (type / name data) | documented |

### Small functions: CollisionMesh

| Address | Name | Bytes | Owner (vtable slot) | What it does | Status |
|---|---|---|---|---|---|
| `0x00D776B0` | CollisionMesh vt+0x1c | 3 | CollisionMesh[1c] | returns 0.0 | documented |
| `0x00D776C0` | CollisionMesh vt+0x24 | 1 | CollisionMesh[24] | empty virtual: does nothing | documented |
| `0x00D7D600` | CollisionMesh vt+0x0 | 6 | CollisionMesh[0] | returns the constant pointer `0x01DC5328` (type / name data) | documented |

### Small functions: CollisionSphere

| Address | Name | Bytes | Owner (vtable slot) | What it does | Status |
|---|---|---|---|---|---|
| `0x00D77400` | CollisionSphere vt+0x1c | 7 | CollisionSphere[1c] | getter: returns the float `+0x510` | documented |
| `0x00D7D140` | CollisionSphere vt+0x0 | 6 | CollisionSphere[0] | returns the constant pointer `0x01DC5314` (type / name data) | documented |

### Small functions: CollisionUserData

| Address | Name | Bytes | Owner (vtable slot) | What it does | Status |
|---|---|---|---|---|---|
| `0x00D72650` | CollisionUserData vt+0x0 | 6 | CollisionUserData[0] | returns the constant pointer `0x01DC52FC` (type / name data) | documented |

### Small functions: Em0010

| Address | Name | Bytes | Owner (vtable slot) | What it does | Status |
|---|---|---|---|---|---|
| `0x00B2E150` | Em0010 vt+0x1c0 | 5 | Em0010[1c0] | thunk: jumps to `0x00ACE740` | documented |
| `0x00B388B0` | Em0010 vt+0x2b4 | 5 | Em0010[2b4] | thunk: jumps to `0x00B32100` | documented |
| `0x00B388C0` | Em0010 vt+0x2b8 | 5 | Em0010[2b8] | thunk: jumps to `0x00B32100` | documented |

### Small functions: Em0030

| Address | Name | Bytes | Owner (vtable slot) | What it does | Status |
|---|---|---|---|---|---|
| `0x00B60B70` | Em0030 vt+0x54 | 5 | Em0030[54] | thunk: jumps to `0x00ACEE90` | replaced |
| `0x00B62D20` | Em0030 vt+0x1c0 | 5 | Em0030[1c0] | thunk: jumps to `0x00ACE740` | replaced |

### Small functions: GetMoneySlotPl0010

| Address | Name | Bytes | Owner (vtable slot) | What it does | Status |
|---|---|---|---|---|---|
| `0x00B79D80` | GetMoneySlotPl0010 vt+0x10 | 1 | GetMoneySlotPl0010[10] | empty virtual: does nothing | documented |
| `0x00B79D90` | GetMoneySlotPl0010 vt+0x14 | 1 | GetMoneySlotPl0010[14] | empty virtual: does nothing | documented |

### Small functions: SignalContext

| Address | Name | Bytes | Owner (vtable slot) | What it does | Status |
|---|---|---|---|---|---|
| `0x0043E870` | SignalContext vt+0x0 | 6 | SignalContext[0] | returns the constant pointer `0x01DC53DC` (type / name data) | documented |

### Small functions: SlashStartSlotPl0010

| Address | Name | Bytes | Owner (vtable slot) | What it does | Status |
|---|---|---|---|---|---|
| `0x00B79DF0` | SlashStartSlotPl0010 vt+0x10 | 1 | SlashStartSlotPl0010[10] | empty virtual: does nothing | documented |
| `0x00B79E00` | SlashStartSlotPl0010 vt+0x14 | 1 | SlashStartSlotPl0010[14] | empty virtual: does nothing | documented |

### Small functions: StateMachineContext

| Address | Name | Bytes | Owner (vtable slot) | What it does | Status |
|---|---|---|---|---|---|
| `0x00B79B20` | StateMachineContext vt+0x0 | 6 | StateMachineContext[0] | returns the constant pointer `0x01DC53C0` (type / name data) | documented |

### Small functions: cCustomObjWorkBase

| Address | Name | Bytes | Owner (vtable slot) | What it does | Status |
|---|---|---|---|---|---|
| `0x00CF9A40` | cCustomObjWorkBase vt+0x14 | 5 | cCustomObjWorkBase[14] | returns 0 / false (pops 1 argument) | documented |

### Small functions: cEm0010Magazine

| Address | Name | Bytes | Owner (vtable slot) | What it does | Status |
|---|---|---|---|---|---|
| `0x00B2B770` | cEm0010Magazine vt+0x44 | 5 | cEm0010Magazine[44] | thunk: jumps to `0x00ACA650` | documented |

### Small functions: cUIWork

| Address | Name | Bytes | Owner (vtable slot) | What it does | Status |
|---|---|---|---|---|---|
| `0x00CAE150` | cUIWork vt+0x10 | 1 | cUIWork[10] | empty virtual: does nothing | documented |

### Small functions: free functions

| Address | Name | Bytes | Owner (vtable slot) | What it does | Status |
|---|---|---|---|---|---|
| `0x00417DF0` | FUN_00417df0 | 1 |  | empty virtual: does nothing | replaced |
| `0x004198E0` | FUN_004198e0 | 1 |  | empty virtual: does nothing | replaced |
| `0x00419DB0` | FUN_00419db0 | 1 |  | empty virtual: does nothing | replaced |
| `0x00419EC0` | FUN_00419ec0 | 1 |  | empty virtual: does nothing | replaced |
| `0x0041A0C0` | FUN_0041a0c0 | 1 |  | empty virtual: does nothing | replaced |
| `0x0041A2B0` | FUN_0041a2b0 | 1 |  | empty virtual: does nothing | replaced |
| `0x0041AB80` | FUN_0041ab80 | 1 |  | empty virtual: does nothing | replaced |
| `0x0041B980` | FUN_0041b980 | 1 |  | empty virtual: does nothing | replaced |
| `0x0041BC30` | FUN_0041bc30 | 1 |  | empty virtual: does nothing | replaced |
| `0x0041C220` | FUN_0041c220 | 1 |  | empty virtual: does nothing | replaced |
| `0x00442A40` | FUN_00442a40 | 1 |  | empty virtual: does nothing | replaced |
| `0x0047F430` | FUN_0047f430 | 1 |  | empty virtual: does nothing | replaced |
| `0x004B6710` | FUN_004b6710 | 1 |  | empty virtual: does nothing | replaced |
| `0x004B6740` | FUN_004b6740 | 1 |  | empty virtual: does nothing | replaced |
| `0x004B6770` | FUN_004b6770 | 1 |  | empty virtual: does nothing | replaced |
| `0x004FB920` | FUN_004fb920 | 1 |  | empty virtual: does nothing | replaced |
| `0x004FB930` | FUN_004fb930 | 1 |  | empty virtual: does nothing | replaced |
| `0x0051B7E0` | FUN_0051b7e0 | 1 |  | empty virtual: does nothing | replaced |
| `0x0051BC40` | FUN_0051bc40 | 1 |  | empty virtual: does nothing | replaced |
| `0x0051BC50` | FUN_0051bc50 | 1 |  | empty virtual: does nothing | replaced |
| `0x0051BC60` | FUN_0051bc60 | 1 |  | empty virtual: does nothing | replaced |
| `0x0057D9D0` | FUN_0057d9d0 | 1 |  | empty virtual: does nothing | replaced |
| `0x0057D9E0` | FUN_0057d9e0 | 1 |  | empty virtual: does nothing | replaced |
| `0x0057E980` | FUN_0057e980 | 10 |  | forwards to its own vtable slot `+0x3f0` | translated |
| `0x0057E990` | FUN_0057e990 | 1 |  | empty virtual: does nothing | replaced |
| `0x0057E9A0` | FUN_0057e9a0 | 1 |  | empty virtual: does nothing | replaced |
| `0x0059F7C0` | FUN_0059f7c0 | 1 |  | empty virtual: does nothing | replaced |
| `0x0059F7D0` | FUN_0059f7d0 | 1 |  | empty virtual: does nothing | replaced |
| `0x0059F7E0` | FUN_0059f7e0 | 1 |  | empty virtual: does nothing | replaced |
| `0x0059F7F0` | FUN_0059f7f0 | 1 |  | empty virtual: does nothing | replaced |
| `0x0059F800` | FUN_0059f800 | 1 |  | empty virtual: does nothing | replaced |
| `0x0059FA90` | FUN_0059fa90 | 3 |  | returns 1.0 | translated |
| `0x005ABBD0` | FUN_005abbd0 | 1 |  | empty virtual: does nothing | replaced |
| `0x005AC240` | FUN_005ac240 | 1 |  | empty virtual: does nothing | replaced |
| `0x005AC9B0` | FUN_005ac9b0 | 1 |  | empty virtual: does nothing | replaced |
| `0x005ACE60` | FUN_005ace60 | 1 |  | empty virtual: does nothing | replaced |
| `0x005ACE70` | FUN_005ace70 | 1 |  | empty virtual: does nothing | replaced |
| `0x005AD240` | FUN_005ad240 | 1 |  | empty virtual: does nothing | replaced |
| `0x005AD680` | FUN_005ad680 | 1 |  | empty virtual: does nothing | replaced |
| `0x005AE530` | FUN_005ae530 | 1 |  | empty virtual: does nothing | replaced |
| `0x005AE7E0` | FUN_005ae7e0 | 1 |  | empty virtual: does nothing | replaced |
| `0x005AF6A0` | FUN_005af6a0 | 1 |  | empty virtual: does nothing | replaced |
| `0x005AFE50` | FUN_005afe50 | 1 |  | empty virtual: does nothing | replaced |
| `0x005B0220` | FUN_005b0220 | 1 |  | empty virtual: does nothing | replaced |
| `0x005B04D0` | FUN_005b04d0 | 1 |  | empty virtual: does nothing | replaced |
| `0x00B2BA60` | FUN_00b2ba60 | 1 |  | empty virtual: does nothing | replaced |
| `0x00B2BAE0` | FUN_00b2bae0 | 1 |  | empty virtual: does nothing | replaced |
| `0x00B7C970` | FUN_00b7c970 | 7 |  | getter: returns the field `+0x870` | translated |
| `0x00B7D790` | FUN_00b7d790 | 3 |  | empty virtual: does nothing (pops 1 argument) | replaced |
| `0x00B7EC80` | FUN_00b7ec80 | 10 |  | calls `0x009c4bf0` on the global object `0x1b5d1e0` | replaced |
| `0x00C206D0` | FUN_00c206d0 | 6 |  | returns the global `DAT_01BEA1A4` | replaced |
| `0x00C209F0` | FUN_00c209f0 | 6 |  | returns the global `DAT_01BEA1A8` | replaced |
| `0x00C73E90` | FUN_00c73e90 | 5 |  | thunk: jumps to `0x00C73380` | partial |
| `0x00C765B0` | FUN_00c765b0 | 9 |  | constructor: clears the first word, returns `this` | documented |
| `0x00C76620` | FUN_00c76620 | 9 |  | constructor: clears the first word, returns `this` | documented |
| `0x00C9DA60` | FUN_00c9da60 | 10 |  | setter: stores its argument in `+0x4` | documented |
| `0x00CACFB0` | FUN_00cacfb0 | 7 |  | getter: returns the field `+0xCC8` | documented |
| `0x00D72970` | FUN_00d72970 | 6 |  | returns the global `DAT_01DC5260` | replaced |
| `0x00D771E0` | FUN_00d771e0 | 7 |  | getter: returns the field `+0x390` | translated |
| `0x00D77200` | FUN_00d77200 | 7 |  | increments the counter `+0x350` | translated |
| `0x00D773C0` | FUN_00d773c0 | 6 |  | returns the global `DAT_01DC52EC` | replaced |
| `0x00D825C0` | FUN_00d825c0 | 3 |  | empty virtual: does nothing (pops 4 arguments) | replaced |
| `0x00D82640` | FUN_00d82640 | 9 |  | constructor: clears the first word, returns `this` | translated |
| `0x00D82DE0` | FUN_00d82de0 | 7 |  | forwards to `0x00d82d10` on the object at `+0` | replaced |
| `0x00D82DF0` | FUN_00d82df0 | 7 |  | forwards to `0x00d82c40` on the object at `+0` | replaced |

### Small functions: shared default virtuals

| Address | Name | Bytes | Owner (vtable slot) | What it does | Status |
|---|---|---|---|---|---|
| `0x0040D840` | AnimFlagObj vt+0x80 | 1 | AnimFlagObj[80] ArmThrowObj[80] … | empty virtual: does nothing | translated |
| `0x0040D850` | AnimFlagObj vt+0x94 | 3 | AnimFlagObj[94] ArmoredCarObj[94] … | returns 0 / false | translated |
| `0x0040D860` | AnimFlagObj vt+0xa0 | 3 | AnimFlagObj[a0] ArmThrowObj[a0] … | returns 0 / false | translated |
| `0x0040D870` | AnimFlagObj vt+0xf0 | 6 | AnimFlagObj[f0] ArmThrowObj[f0] … | returns 1 | translated |
| `0x0040D880` | AnimFlagObj vt+0x11c | 3 | AnimFlagObj[11c] ArmThrowObj[11c] … | empty virtual: does nothing (pops 1 argument) | translated |
| `0x0040D890` | AnimFlagObj vt+0x120 | 1 | AnimFlagObj[120] ArmThrowObj[120] … | empty virtual: does nothing | translated |
| `0x0040D8A0` | AnimFlagObj vt+0x124 | 4 | AnimFlagObj[124] ArmThrowObj[124] … | returns −1 | translated |
| `0x0040D8B0` | AnimFlagObj vt+0x138 | 3 | AnimFlagObj[138] ArmThrowObj[138] … | returns 0 / false | translated |
| `0x0040D8C0` | AnimFlagObj vt+0x13c | 3 | AnimFlagObj[13c] ArmThrowObj[13c] … | returns 0 / false | translated |
| `0x0040D8D0` | AnimFlagObj vt+0x140 | 7 | AnimFlagObj[140] ArmThrowObj[140] … | returns 4.0 | translated |
| `0x0040D8E0` | AnimFlagObj vt+0x144 | 7 | AnimFlagObj[144] ArmThrowObj[144] … | returns 4.1 | translated |
| `0x0040D8F0` | AnimFlagObj vt+0x148 | 7 | AnimFlagObj[148] ArmThrowObj[148] … | returns 6.5 | translated |
| `0x0040D900` | AnimFlagObj vt+0x150 | 3 | AnimFlagObj[150] ArmThrowObj[150] … | empty virtual: does nothing (pops 2 arguments) | translated |
| `0x0040D910` | AnimFlagObj vt+0x158 | 8 | AnimFlagObj[158] ArmThrowObj[158] … | returns 1 (pops 2 arguments) | translated |
| `0x0040D920` | AnimFlagObj vt+0x15c | 3 | AnimFlagObj[15c] ArmoredCarObj[15c] … | empty virtual: does nothing (pops 2 arguments) | translated |
| `0x0040D930` | AnimFlagObj vt+0x160 | 3 | AnimFlagObj[160] ArmThrowObj[160] … | empty virtual: does nothing (pops 1 argument) | translated |
| `0x0040D940` | AnimFlagObj vt+0x170 | 8 | AnimFlagObj[170] ArmThrowObj[170] … | returns 1 (pops 1 argument) | translated |
| `0x0040D950` | AnimFlagObj vt+0x17c | 3 | AnimFlagObj[17c] ArmThrowObj[17c] … | returns 0 / false | translated |
| `0x0040D960` | AnimFlagObj vt+0x180 | 3 | AnimFlagObj[180] ArmThrowObj[180] … | returns 0 / false | translated |
| `0x0040D970` | AnimFlagObj vt+0x184 | 6 | AnimFlagObj[184] ArmThrowObj[184] … | returns −1 (pops 3 arguments) | translated |
| `0x0040D980` | AnimFlagObj vt+0x188 | 3 | AnimFlagObj[188] ArmThrowObj[188] … | empty virtual: does nothing (pops 2 arguments) | translated |
| `0x0040D990` | AnimFlagObj vt+0x18c | 10 | AnimFlagObj[18c] ArmThrowObj[18c] … | forwards to its own vtable slot `+0x194` | translated |
| `0x0040D9A0` | AnimFlagObj vt+0x190 | 6 | AnimFlagObj[190] ArmThrowObj[190] … | returns 1 | translated |
| `0x0040D9B0` | AnimFlagObj vt+0x194 | 6 | AnimFlagObj[194] ArmThrowObj[194] … | returns 1 | translated |
| `0x0040D9C0` | AnimFlagObj vt+0x1a0 | 5 | AnimFlagObj[1a0] ArmThrowObj[1a0] … | returns 0 / false (pops 2 arguments) | translated |
| `0x0040D9D0` | AnimFlagObj vt+0x1b0 | 5 | AnimFlagObj[1b0] ArmThrowObj[1b0] … | returns 0 / false (pops 1 argument) | translated |
| `0x0040D9E0` | AnimFlagObj vt+0x1c0 | 3 | AnimFlagObj[1c0] ArmThrowObj[1c0] … | empty virtual: does nothing (pops 2 arguments) | translated |
| `0x0040D9F0` | AnimFlagObj vt+0x1c4 | 3 | AnimFlagObj[1c4] ArmThrowObj[1c4] … | empty virtual: does nothing (pops 3 arguments) | translated |
| `0x0040DA00` | AnimFlagObj vt+0x1c8 | 1 | AnimFlagObj[1c8] ArmThrowObj[1c8] … | empty virtual: does nothing | translated |
| `0x0040DA10` | AnimFlagObj vt+0x1cc | 1 | AnimFlagObj[1cc] ArmThrowObj[1cc] … | empty virtual: does nothing | translated |
| `0x0040DA30` | AnimFlagObj vt+0x1d8 | 7 | AnimFlagObj[1d8] ArmThrowObj[1d8] … | getter: returns the field `+0x68C` | documented |
| `0x0040DA40` | AnimFlagObj vt+0x1dc | 3 | AnimFlagObj[1dc] ArmThrowObj[1dc] … | returns 0 / false | translated |
| `0x0040DA50` | AnimFlagObj vt+0x1e0 | 1 | AnimFlagObj[1e0] ArmThrowObj[1e0] … | empty virtual: does nothing | translated |
| `0x0040DA60` | AnimFlagObj vt+0x1e4 | 1 | AnimFlagObj[1e4] ArmThrowObj[1e4] … | empty virtual: does nothing | translated |
| `0x0040DA70` | AnimFlagObj vt+0x1e8 | 1 | AnimFlagObj[1e8] ArmThrowObj[1e8] … | empty virtual: does nothing | translated |
| `0x0040DA80` | AnimFlagObj vt+0x1ec | 1 | AnimFlagObj[1ec] ArmThrowObj[1ec] … | empty virtual: does nothing | translated |
| `0x0040DAA0` | AnimFlagObj vt+0x1f4 | 7 | AnimFlagObj[1f4] ArmThrowObj[1f4] … | getter: returns the field `+0x6B4` | documented |
| `0x0040DAC0` | AnimFlagObj vt+0x1fc | 7 | AnimFlagObj[1fc] ArmThrowObj[1fc] … | getter: returns the field `+0x6B8` | translated |
| `0x0040DAD0` | AnimFlagObj vt+0x200 | 3 | AnimFlagObj[200] ArmoredCarObj[200] … | returns 0 / false | translated |
| `0x0040DAE0` | AnimFlagObj vt+0x20c | 3 | AnimFlagObj[20c] ArmThrowObj[20c] … | returns 1.0 | translated |
| `0x0040DAF0` | AnimFlagObj vt+0x210 | 3 | AnimFlagObj[210] ArmThrowObj[210] … | returns 0 / false | documented |
| `0x0040DB00` | AnimFlagObj vt+0x220 | 3 | AnimFlagObj[220] ArmoredCarObj[220] … | empty virtual: does nothing (pops 1 argument) | translated |
| `0x0040DB10` | AnimFlagObj vt+0x224 | 3 | AnimFlagObj[224] ArmThrowObj[224] … | empty virtual: does nothing (pops 2 arguments) | translated |
| `0x0040DB20` | AnimFlagObj vt+0x228 | 6 | AnimFlagObj[228] ArmThrowObj[228] … | returns 1 | translated |
| `0x0040DB30` | AnimFlagObj vt+0x22c | 6 | AnimFlagObj[22c] ArmThrowObj[22c] … | returns 1 | translated |
| `0x0040DB40` | AnimFlagObj vt+0x230 | 3 | AnimFlagObj[230] ArmThrowObj[230] … | returns 0 / false | translated |
| `0x0040DB50` | AnimFlagObj vt+0x234 | 3 | AnimFlagObj[234] ArmThrowObj[234] … | returns 0 / false | translated |
| `0x0040DB60` | AnimFlagObj vt+0x238 | 3 | AnimFlagObj[238] ArmThrowObj[238] … | returns 0 / false | translated |
| `0x0040DB70` | AnimFlagObj vt+0x23c | 3 | AnimFlagObj[23c] ArmThrowObj[23c] … | returns 0 / false | translated |
| `0x0040DB80` | AnimFlagObj vt+0x244 | 6 | AnimFlagObj[244] ArmThrowObj[244] … | returns 1 | translated |
| `0x0040DB90` | ArmThrowObj vt+0x24c | 3 | ArmThrowObj[24c] ArmoredCarObj[24c] … | empty virtual: does nothing (pops 1 argument) | translated |
| `0x0040DBA0` | AnimFlagObj vt+0x250 | 3 | AnimFlagObj[250] ArmThrowObj[250] … | returns 0 / false | translated |
| `0x0040DBB0` | AnimFlagObj vt+0x258 | 3 | AnimFlagObj[258] ArmThrowObj[258] … | empty virtual: does nothing (pops 3 arguments) | translated |
| `0x0040DBC0` | AnimFlagObj vt+0x260 | 3 | AnimFlagObj[260] ArmThrowObj[260] … | empty virtual: does nothing (pops 2 arguments) | translated |
| `0x0040DBD0` | AnimFlagObj vt+0x264 | 8 | AnimFlagObj[264] ArmThrowObj[264] … | returns 1 (pops 1 argument) | translated |
| `0x0040DBE0` | AnimFlagObj vt+0x268 | 5 | AnimFlagObj[268] ArmThrowObj[268] … | returns 0 / false (pops 3 arguments) | translated |
| `0x0040DBF0` | AnimFlagObj vt+0x26c | 5 | AnimFlagObj[26c] ArmThrowObj[26c] … | returns 0 / false (pops 3 arguments) | translated |
| `0x0040DC00` | AnimFlagObj vt+0x270 | 3 | AnimFlagObj[270] ArmThrowObj[270] … | returns 0 / false | translated |
| `0x0040DC10` | AnimFlagObj vt+0x274 | 3 | AnimFlagObj[274] ArmThrowObj[274] … | returns 0 / false | translated |
| `0x0040DC20` | AnimFlagObj vt+0x278 | 1 | AnimFlagObj[278] ArmThrowObj[278] … | empty virtual: does nothing | translated |
| `0x0040DC30` | AnimFlagObj vt+0x280 | 8 | AnimFlagObj[280] ArmThrowObj[280] … | returns 1 (pops 4 arguments) | translated |
| `0x0040DC40` | AnimFlagObj vt+0x284 | 8 | AnimFlagObj[284] ArmThrowObj[284] … | returns 1 (pops 4 arguments) | translated |
| `0x0040DC50` | AnimFlagObj vt+0x288 | 8 | AnimFlagObj[288] ArmThrowObj[288] … | returns 1 (pops 4 arguments) | translated |
| `0x0040DC60` | AnimFlagObj vt+0x28c | 6 | AnimFlagObj[28c] ArmThrowObj[28c] … | returns 1 | translated |
| `0x0040DC70` | AnimFlagObj vt+0x290 | 6 | AnimFlagObj[290] ArmThrowObj[290] … | returns 1 | translated |
| `0x0040DC80` | AnimFlagObj vt+0x294 | 1 | AnimFlagObj[294] ArmThrowObj[294] … | empty virtual: does nothing | translated |
| `0x0040DC90` | AnimFlagObj vt+0x298 | 1 | AnimFlagObj[298] ArmThrowObj[298] … | empty virtual: does nothing | translated |
| `0x0040DCA0` | AnimFlagObj vt+0x29c | 1 | AnimFlagObj[29c] ArmThrowObj[29c] … | empty virtual: does nothing | translated |
| `0x0040DCB0` | AnimFlagObj vt+0x2a0 | 1 | AnimFlagObj[2a0] ArmThrowObj[2a0] … | empty virtual: does nothing | translated |
| `0x0040DCC0` | AnimFlagObj vt+0x2a4 | 1 | AnimFlagObj[2a4] ArmThrowObj[2a4] … | empty virtual: does nothing | translated |
| `0x0040DCD0` | AnimFlagObj vt+0x2a8 | 1 | AnimFlagObj[2a8] ArmThrowObj[2a8] … | empty virtual: does nothing | translated |
| `0x0040DCE0` | AnimFlagObj vt+0x2ac | 1 | AnimFlagObj[2ac] ArmThrowObj[2ac] … | empty virtual: does nothing | translated |
| `0x0040DCF0` | AnimFlagObj vt+0x2b0 | 1 | AnimFlagObj[2b0] ArmThrowObj[2b0] … | empty virtual: does nothing | translated |
| `0x0040DD00` | AnimFlagObj vt+0x2b4 | 1 | AnimFlagObj[2b4] ArmThrowObj[2b4] … | empty virtual: does nothing | translated |
| `0x0040DD10` | AnimFlagObj vt+0x2b8 | 1 | AnimFlagObj[2b8] ArmThrowObj[2b8] … | empty virtual: does nothing | translated |
| `0x0040DD20` | AnimFlagObj vt+0x2bc | 1 | AnimFlagObj[2bc] ArmThrowObj[2bc] … | empty virtual: does nothing | translated |
| `0x0040DD30` | AnimFlagObj vt+0x2c0 | 1 | AnimFlagObj[2c0] ArmThrowObj[2c0] … | empty virtual: does nothing | translated |
| `0x0040DD40` | AnimFlagObj vt+0x2c4 | 1 | AnimFlagObj[2c4] ArmThrowObj[2c4] … | empty virtual: does nothing | translated |
| `0x0040DD50` | AnimFlagObj vt+0x2c8 | 1 | AnimFlagObj[2c8] ArmThrowObj[2c8] … | empty virtual: does nothing | translated |
| `0x0040DD60` | AnimFlagObj vt+0x2cc | 1 | AnimFlagObj[2cc] ArmThrowObj[2cc] … | empty virtual: does nothing | translated |
| `0x0040DD70` | AnimFlagObj vt+0x2d0 | 1 | AnimFlagObj[2d0] ArmThrowObj[2d0] … | empty virtual: does nothing | translated |
| `0x0040DD80` | AnimFlagObj vt+0x2d4 | 6 | AnimFlagObj[2d4] ArmThrowObj[2d4] … | returns 1 | translated |
| `0x0040DD90` | AnimFlagObj vt+0x2e0 | 1 | AnimFlagObj[2e0] ArmThrowObj[2e0] … | empty virtual: does nothing | translated |
| `0x0040DDA0` | AnimFlagObj vt+0x2e8 | 1 | AnimFlagObj[2e8] ArmThrowObj[2e8] … | empty virtual: does nothing | translated |
| `0x0040DDB0` | AnimFlagObj vt+0x2ec | 1 | AnimFlagObj[2ec] ArmThrowObj[2ec] … | empty virtual: does nothing | translated |
| `0x0040DDD0` | AnimFlagObj vt+0x2fc | 3 | AnimFlagObj[2fc] ArmThrowObj[2fc] … | returns 0 / false | translated |
| `0x0040DDE0` | AnimFlagObj vt+0x310 | 3 | AnimFlagObj[310] ArmoredCarObj[310] … | empty virtual: does nothing (pops 3 arguments) | translated |
| `0x0040DE00` | AnimFlagObj vt+0x24 | 3 | AnimFlagObj[24] ArmoredCarObj[24] … | returns 1.0 | translated |
| `0x0040DE20` | AnimFlagObj vt+0x98 | 7 | AnimFlagObj[98] ArmoredCarObj[98] … | getter: returns the field `+0x4B0` | translated |
| `0x0040E5E0` | ArmThrowObj vt+0x14c | 5 | ArmThrowObj[14c] Ba0041[14c] … | returns 0 / false (pops 2 arguments) | translated |
| `0x0040E5F0` | ArmThrowObj vt+0x154 | 3 | ArmThrowObj[154] Ba0041[154] … | empty virtual: does nothing (pops 3 arguments) | translated |
| `0x0040E600` | ArmThrowObj vt+0x178 | 3 | ArmThrowObj[178] Ba0041[178] … | empty virtual: does nothing (pops 1 argument) | translated |
| `0x0040E610` | ArmThrowObj vt+0x1b4 | 3 | ArmThrowObj[1b4] Ba0041[1b4] … | empty virtual: does nothing (pops 2 arguments) | translated |
| `0x0040E620` | AnimFlagObj vt+0x254 | 3 | AnimFlagObj[254] ArmThrowObj[254] … | empty virtual: does nothing (pops 2 arguments) | translated |
| `0x0040E630` | ArmThrowObj vt+0x2f4 | 3 | ArmThrowObj[2f4] Ba0041[2f4] … | empty virtual: does nothing (pops 1 argument) | translated |
| `0x004B7B80` | lib::AllocatedArray<Entity*> vt+0x14 | 3 | lib::AllocatedArray<Entity*>[14] lib::Array<Entity*>[14] … | empty virtual: does nothing (pops 1 argument) | translated |
| `0x004EC3C0` | ArmThrowObj vt+0x31c | 1 | ArmThrowObj[31c] Ba0041[31c] … | empty virtual: does nothing | translated |
| `0x004ED870` | BehaviorEmBase vt+0x350 | 10 | BehaviorEmBase[350] E3_EnemyBoard[350] … | forwards to its own vtable slot `+0x34c` | translated |
| `0x00B2E040` | Em0010RPGBullet vt+0x44 | 5 | Em0010RPGBullet[44] Em8010RPGBullet[44] … | thunk: jumps to `0x00A9D130` | documented |
| `0x00B7A080` | Pl0000 vt+0x5c | 1 | Pl0000[5c] Pl1400[5c] … | empty virtual: does nothing | translated |
| `0x00B7AD80` | Pl0000 vt+0x324 | 7 | Pl0000[324] Pl1400[324] … | getter: returns the field `+0x8A0` | translated |
| `0x00B7EC70` | Pl0000 vt+0x288 | 8 | Pl0000[288] Pl1400[288] … | returns 1 (pops 4 arguments) | translated |
| `0x00C67850` | lib::Archive vt+0x6c | 5 | lib::Archive[6c] lib::InputArchive[6c] … | returns false (byte) (pops 1 argument) | translated |
| `0x00C67860` | lib::Archive vt+0x68 | 5 | lib::Archive[68] lib::InputArchive[68] … | returns false (byte) (pops 1 argument) | translated |
| `0x00C67870` | lib::Archive vt+0x64 | 5 | lib::Archive[64] lib::InputArchive[64] … | returns false (byte) (pops 1 argument) | translated |
| `0x00C67880` | lib::Archive vt+0x60 | 5 | lib::Archive[60] lib::InputArchive[60] … | returns false (byte) (pops 1 argument) | translated |
| `0x00C67890` | lib::Archive vt+0x5c | 5 | lib::Archive[5c] lib::InputArchive[5c] … | returns false (byte) (pops 1 argument) | translated |
| `0x00C678A0` | lib::Archive vt+0x58 | 5 | lib::Archive[58] lib::InputArchive[58] … | returns false (byte) (pops 1 argument) | translated |
| `0x00C678B0` | lib::Archive vt+0x54 | 5 | lib::Archive[54] lib::InputArchive[54] … | returns false (byte) (pops 1 argument) | translated |
| `0x00C678C0` | lib::Archive vt+0x50 | 5 | lib::Archive[50] lib::InputArchive[50] … | returns false (byte) (pops 1 argument) | translated |
| `0x00C678D0` | lib::Archive vt+0x4c | 5 | lib::Archive[4c] lib::InputArchive[4c] … | returns false (byte) (pops 1 argument) | translated |
| `0x00C678E0` | lib::Archive vt+0x48 | 5 | lib::Archive[48] lib::InputArchive[48] … | returns false (byte) (pops 1 argument) | translated |
| `0x00C678F0` | lib::Archive vt+0x44 | 5 | lib::Archive[44] lib::InputArchive[44] … | returns false (byte) (pops 1 argument) | translated |
| `0x00C67970` | lib::InputArchive vt+0x0 | 3 | lib::InputArchive[0] lib::InputBinaryArchive<unsigned_char_const*,unsigned_char>[0] … | returns true (byte) | translated |
| `0x00CB3880` | ContentCheckFrameBase vt+0x4 | 1 | ContentCheckFrameBase[4] ContentCheckWindowBase[4] … | empty virtual: does nothing | translated |
| `0x00CCAB60` | cUIPrimWorkBase vt+0x10 | 3 | cUIPrimWorkBase[10] cUIPrimWorkFan[10] … | returns 0 / false | translated |
| `0x00D89870` | BattleCollisionManagerImplement::MainUpdateForPauseSlot vt+0x4 | 7 | BattleCollisionManagerImplement::MainUpdateForPauseSlot[4] BehaviorDebrisActor::ExplosionSlot[4] … | forwards to its own vtable slot `+0x10` | translated |
| `0x00D89880` | BattleCollisionManagerImplement::MainUpdateForPauseSlot vt+0x8 | 7 | BattleCollisionManagerImplement::MainUpdateForPauseSlot[8] BehaviorDebrisActor::ExplosionSlot[8] … | forwards to its own vtable slot `+0x14` | translated |
| `0x00D89890` | BattleCollisionManagerImplement::MainUpdateForPauseSlot vt+0xc | 7 | BattleCollisionManagerImplement::MainUpdateForPauseSlot[c] BehaviorDebrisActor::ExplosionSlot[c] … | forwards to its own vtable slot `+0x18` | translated |

### Engine helpers (0x0040xxxx)

| Address | Name | Bytes | Owner (vtable slot) | What it does | Status |
|---|---|---|---|---|---|
| `0x00401040` | array callback loop | 39 |  | calls the callback once per element, from the last index down to 0 (a `vector destructor iterator`) | middleware |
| `0x00401070` | array callback loop (with return) | 48 |  | as `0x00401040` and returns the last callback's result; size = count × stride | middleware |
| `0x00401F90` | shared pointer assign | 104 |  | copies a (pointer, control block) pair, taking a reference on the new block and releasing the old one (destroys the object at 0 strong, the block at 0 weak) | middleware |
| `0x004020E0` | heap allocator proxy setup | 205 |  | wraps a `sys::AllocatorByHeap` in an `AllocatorProxy::CoreT` and its shared core (strong = weak = 1), assigns it with `0x00401F90`; true when the proxy is set | middleware |
| `0x004025B0` | hit record: real damage kind | 39 |  | true unless the record's kind (`+0`) is 0, 1, 2, 0x1B0 or 0x147 (the kinds that never damage objects) | documented |
| `0x004027C0` | entity: dead-or-dying test | 35 |  | true when the entity's hit points `+0x870` are at most the truncated float argument | documented |
| `0x00404B90` | sound: post on the global listener | 28 |  | gets the sound system (`0x00E26E90`) and posts the event argument through `0x00E22F10` | documented |
| `0x004066F0` | debug lock enter | 100 |  | per-thread recursion counter: unless debugging is off (`DAT_01885D68` = 1) the first entry takes the global lock (`0x00DD72E0`) | middleware |
| `0x00406760` | debug lock leave | 61 |  | counterpart of `0x004066F0`: the last leave releases the lock (`0x00DD7320`) | middleware |
| `0x00407B10` | sound: set a value on the sound system | 40 |  | `0x00E368B0(a, b)` when the sound system exists | documented |
| `0x00407B40` | sound: read a value | 42 |  | `0x00E36970(a)`, −1.0 without the sound system | documented |
| `0x0040AC60` | 0x8C-byte record copy | 502 |  | copies a record of shorts and words (0x00..0x46 shorts, a 0x40-byte block at 0x48, 0x68..0x7A shorts, four bytes at 0xF8..0xFB, 0x7E..0x8A shorts); plain assignment operator | documented |
| `0x0040B190` | transform block reset | 108 |  | zeroes a 0x80-byte block and sets the four diagonal entries of its 4×4 matrix (+0x10 / +0x38 / +0x24 / +0x4C as written) and the scale (+0x68..+0x70) to 1.0, `+0x74` = −1 | documented |
| `0x004039A0` | model-bound helper init | 225 |  | binds a helper object (sound / effect source) to an owner: `+0x110` = owner handle, `+0x140` = bone, `+0x144` = −1, attaches to the owner's model `+0x4F0`; owners without a model name (`+0x79C` = 0) print their object id as a warning; clears `+0x120..+0x13C` | documented |
| `0x00405140` | path / camera keyframe init | 209 |  | copies two vec4 (start `+0x10`, end `+0x20`), stores id / kind / two floats / a word, `+0x44` = −1.0, `+0x6C` / `+0x7C` = 1.0, `+0x80` / `+0x8C` = −1 | documented |
| `0x00405230` | trigger area work init | 112 |  | `+0x18` = 12.0, `+0x10` = 0.5, short id `+4` = −1, flags cleared, `+0x60` = −1, `+0x64` = 1 | documented |
| `0x004055E0` | `Slot` scalar deleting destructor | 31 | Slot[0] | resets the vtable to `Slot`, frees when bit 0 is set | middleware |

### Ba0012 (TOWER, `ba0012`): the roof's bell-tower pillars
`Ba0012` is placed by RAY's roof sub-phases. Its action `+0x618`: 0 idle, 1 hit, 2 broken, 3 fall. Hit points `+0xB30` (400), `+0xB34` = 400 max; it only takes hits whose attacker is RAY (`0x20200`). At 0 (and when Raiden's hit points `+0x870` allow it) the meshes named like `DAT_0163B600` are shown and `DAT_0163B5FC`'s hidden (the damaged variant), `+0xB38` = broken. It does not move in R-00 (RAY agent's note); the code is documented for completeness.

| Address | Name | Bytes | Owner (vtable slot) | What it does | Status |
|---|---|---|---|---|---|
| `0x00402820` | Ba0012 vt+0x40 init | 59 | Ba0012[40] | base init (`0x00AC7530`); `0x00AC1EE0`; hit points 400 / max 400, flags cleared | documented |
| `0x00403440` | Ba0012 action 0 (idle) | 72 |  | first frame: motion `0000` (blend 16 frames, 0.2667 s), the helper `0x00402AA0` | documented |
| `0x00403490` | Ba0012 action 3 (fall) | 182 |  | step 0: motion `0002` (non-looping, flag 0x8000000) + helpers `0x00402AA0` / `0x004031C0`, the effect slot `+0xB60` at 10.0; step 1: at the motion's end the next step and the end call (vt+0x20, `+0xB3C` = 1); steps 2 / 3: `0x009FDDE0` (removed) | documented |
| `0x00403910` | Ba0012 vt+0x44 shutdown | 81 | Ba0012[44] | frees the hit list `+0x67C` (count `+0x684`), then the base shutdowns | documented |
| `0x00403A90` | Ba0012 hit intake | 453 |  | walks this frame's hit records `+0x67C` (0x150 bytes each): the first damaging one (`0x004025B0`) whose attacker is RAY: action 1 if idle, hit points −= damage; at ≤ 0 swaps the mesh set to the damaged one and sets `+0xB38` | documented |
| `0x00403C70` | Ba0012 vt+0x48 update | 339 | Ba0012[48] | hit intake, base update, clears the hit list; finds the four placed pillars `HASHIRA1`..`HASHIRA4` (object `0xD0014`) and links them | documented |
| `0x00403E30` | Ba0012 action 1 (hit) | 224 |  | motion `0003` (4 frames), binds the helper to RAY's model, then at the end back to action 0 and the effect at 10.0 | documented |
| `0x00403F10` | Ba0012 action 2 (broken) | 611 |  | as action 1 with the motion `0003` at 16 frames; applies the damage swap (`0x00403560`); falls (action 0 + `+0xB40`++) unless RAY is in action 0x2B with `+0x1FF4` set and step < 4 | documented |
| `0x00404180` | Ba0012 vt+0x4C think | 254 | Ba0012[4c] | base update; looks RAY up (`0x00A7F600(0x20200)`); RAY in action 0x2B (`+0x1FF4` set, step < 4) while the tower idles / is hit → action 2; then runs actions 0..3 | documented |
| `0x00404BD0` | Ba0012: set fall request | 33 |  | `+0xB34` = 1 with two parameters `+0xB38` / `+0xB3C` | documented |

### Shared object base (BehaviorAppBase family): small accessors

| Address | Name | Bytes | Owner (vtable slot) | What it does | Status |
|---|---|---|---|---|---|
| `0x0040DA20` | base vt+0x1D4 setter | 13 | AnimFlagObj[1d4] ArmThrowObj[1d4] … | stores the argument in `+0x68C` (the Zandatsu-able flag of enemies; vt+0x1D8 reads it) | documented |
| `0x0040DA90` | base vt+0x1F0 setter | 13 | AnimFlagObj[1f0] ArmThrowObj[1f0] … | stores the argument in `+0x6B4` | documented |
| `0x0040DAB0` | base vt+0x1F8 setter | 13 | AnimFlagObj[1f8] ArmThrowObj[1f8] … | stores the argument in `+0x6B8` | documented |
| `0x0040DDC0` | base vt+0x2F8 | 12 | AnimFlagObj[2f8] ArmThrowObj[2f8] … | debug print of a fixed message (`DAT_0163C108`): the unimplemented-slot warning | documented |
| `0x0040DE30` | base vt+0x27C lock-on point | 42 | AnimFlagObj[27c] ArmThrowObj[27c] … | the object's position `+0x40..+0x4C` with y + 1.4 m (the default lock-on / look-at point) | documented |
| `0x0040DE70` | base vt+0x38 | 22 | AnimFlagObj[38] ArmThrowObj[38] … | returns the object when neither of the two low bits of `+0x4C8` is set, else null | documented |
| `0x0040E660` | base vt+0x28 setter | 13 | ArmThrowObj[28] Ba0041[28] … | stores the argument in `+0x4E0` | documented |
| `0x0040E950` | entity handle reset | 44 |  | a 0x24-byte handle: zero / −1 / −1 / −1 / −2 / 0 / −1 and flags `0x01010000` | documented |
| `0x0040EA80` | RTTI cast to `DAT_01BE9C28` | 42 |  | returns the object when its runtime type (vt+4) matches the class descriptor `0x01BE9C28`, else null | middleware |
| `0x00412580` | RTTI cast to `DAT_01BE9DB8` | 42 |  | as `0x0040EA80` for class descriptor `0x01BE9DB8` | middleware |
| `0x0041C960` | RTTI cast to `DAT_01BE9DB8` (second copy) | 42 |  | same as `0x00412580` | middleware |
| `0x00410130` | pack a 5-5-5-5 colour | 52 |  | packs four 5-bit fields and a flag bit into a 21-bit word | documented |
| `0x00410540` | hit list allocation (0x150 records) | 121 |  | allocates `count × 0x150` bytes (the per-frame hit records) unless already done; prints the allocator's free size on failure; `+8` = count, `+0x10` = 1 | documented |
| `0x0041C8E0` | list allocation (12-byte records) | 121 |  | the same pattern for 12-byte records | documented |
| `0x004117D0` | model-bound helper init (by bone) | 122 |  | as `0x004039A0` with the bone given directly (no name lookup) | documented |
| `0x00412450` | object update with a dt of 1/60 | 53 |  | calls vt+0x320 with 1/60 s, then vt+0x318 while the step `+0x61C` < 2, else vt+0x314 | documented |
| `0x004161B0` | `+0x360` is 0 | 29 |  | true when the state word `+0x360` is 0 | documented |
| `0x004168F0` | game flag clear | 31 |  | clears bit `n` of the global flag words `DAT_01BEA060` (MSB-first bit order) | documented |
| `0x00416910` | game flag test | 33 |  | tests bit `n` of `DAT_01BEA060` (MSB-first) | documented |

### Sam (`Em0020`): helpers and actions in 0x0041xxxx
Action ids are Sam's (`exec` = the execute dispatcher `0x00439190`, `think` = `0x00438A80`). Motion numbers are animation-map ids (`em0020_animationMap.bxm`), played with a 0.2 s blend unless noted. `0x7xxxx` actions are the QTE with Raiden (his side in `0x00418EF0` / `0x00419560`), `0x2000xx` paired events.

| Address | Name | Bytes | Owner (vtable slot) | What it does | Status |
|---|---|---|---|---|---|
| `0x00416F50` | Sam: damaged-body meshes | 394 |  | finds the meshes `_dam1_CBODY` / `_dam1_LBODY` / `_dam1_RBODY` (stored in `+0xF70..+0xF78`) and hides them (draw flag bit 0 cleared) | documented |
| `0x004170E0` | Sam: probe `+0x119C` | 50 |  | `0x00907640(slot, 0, zero vector)`, its answer passed back (a probe; `0x0042E3D0` tests it) | translated |
| `0x00417120` | Sam: effect slot `+0x11A0` reset | 50 |  | same for `+0x11A0` | translated |
| `0x00417160` | Sam: effect slot `+0x11A4` reset | 50 |  | same for `+0x11A4` | translated |
| `0x004171A0` | Sam: effect slot `+0x11A8` reset | 50 |  | same for `+0x11A8` | translated |
| `0x004171E0` | Sam: timer `+0x10E4` running | 24 |  | true while the float `+0x10E4` > 0 | documented |
| `0x00417210` | Sam vt+0x184 | 34 | Em0020[184] | −1 without an argument; else 5 when vt+0x17C holds, −1 otherwise | documented |
| `0x00417250` | Sam: look-at IK targets | 277 |  | target = Raiden's position + 1.2 m (when found); the head / spine look-at nodes are enabled unless global flags `0x42000000` or Sam's `+0x1064` bits `0x2000000` / `0x8000000` / `0x10000000` / `0x20000000` or motion flag 0x13 forbid it; both nodes (`0x00A84720` / `0x00A84780`) get the target at weight 1 | translated |
| `0x00417370` | Sam: motion progress counters | 227 |  | while Raiden is linked (`+0xA84`) and Sam is not in `0x70000` steps 0..1: adds the frames two motion layers advanced into `+0x13C8` / `+0x13CC`; playback rate `+0x11C8` (1.0 → normal, else mode 2) | documented |
| `0x004175D0` | Sam exec 0x10002 | 95 |  | unit `0x24`, then root motion | documented |
| `0x00417690` | Sam exec 0x60000 | 121 |  | stops the event voice (`0x009C6930`), unit `0x20` (non-looping), root motion | documented |
| `0x004178E0` | Sam exec 0x20003: big turn left | 626 |  | unit `0x31` → at its end `0x28` (a 150-frame hold `+0x920`) → frame end reached → `0x32` → `SetWait`; while turning (steps < 5) adds 20° to the four aim angles `+0x8F0..+0x8FC` and turns toward the target (vt+0x308: rate 0.1, 0.01°, 5°); the hold timer counts down by dt | documented |
| `0x00417B70` | Sam exec 0x20004: big turn right | 607 |  | as `0x20003` with units `0x34` / `0x29` / `0x35` and −20° | documented |
| `0x00418090` | Sam: set a target point | 52 |  | `+0x10F0..+0x10FC` = the vector, `+0x1100` = 0 | documented |
| `0x004180D0` | Sam: camera behind test | 91 |  | true when the camera's yaw `+0x1E4` (`DAT_01BEB8C0`) is within ±30° or beyond ±150° | documented |
| `0x00418130` | Sam: copy a 0x90-byte work block | 237 |  | assignment of a record (handle + 0x8C bytes) | documented |
| `0x00418220` | Sam: speed check (empty) | 89 |  | computes the time scale × 0.49 × distance × 0.08 < 0.4; both branches return (dead code) | documented |
| `0x00418280` | Sam: battle work reset | 283 |  | `+0x1204` = 1, `+0x1414` = 200, wall bound `+0x1480` = 7.6, speed `+0x12B0` = 2.0, push vectors `+0x1270` / `+0x12A0` (y −1.0), `+0x1278` 0.6, clears the clock / counters (`+0x13C0`, `+0x13C8`, `+0x13D0`, `+0x13E4`, `+0x1228`, `+0x11FC`, `+0x123C`, `+0x11F8`, `+0x121C`, `+0x1220`, `+0x13AC`, `+0x1208`, `+0x120C`, `+0x11F0`) | translated |
| `0x004185B0` | Sam exec 0x70000: QTE start | 115 |  | step 0 → 1: `+0x11FC` = 1, unit `0xA2` by direct id (`0x00AA3F60`), counts its length into `+0x13D0`; root motion | documented |
| `0x00418630` | Sam exec 0x70001 | 116 |  | QTE pose: unit `0x87`, root motion | documented |
| `0x004186B0` | Sam exec 0x70002 | 116 |  | unit `0x88` | documented |
| `0x00418730` | Sam exec 0x70003 | 116 |  | unit `0x8A` | documented |
| `0x004187B0` | Sam exec 0x70004 | 116 |  | unit `0x8C` | documented |
| `0x00418830` | Sam exec 0x70008 | 116 |  | unit `0x169` | documented |
| `0x004188B0` | Sam exec 0x70009 | 116 |  | unit `0x8F` | documented |
| `0x00418930` | Sam exec 0x7000A | 116 |  | unit `0x90` | documented |
| `0x004189B0` | Sam exec 0x7000B | 141 |  | unit `0x91`; Sam's yaw `+0x94` += 90° | documented |
| `0x00418A50` | Sam exec 0x7000D | 139 |  | unit `0x94`; `+0x10C0` (Raiden's input success) cleared; length added to `+0x13D0` | documented |
| `0x00418B00` | Sam exec 0x70010 | 139 |  | unit `0x97`, as `0x7000D` | documented |
| `0x00418BB0` | Sam exec 0x70013 | 139 |  | unit `0x9A`, as `0x7000D` | documented |
| `0x00418C60` | Sam exec 0x70016 | 139 |  | unit `0x9D`, as `0x7000D` | documented |
| `0x00418D40` | Sam exec 0x7001C | 145 |  | unit `0xA4`, as `0x7000D`; `+0x13E0` cleared in step 1 | documented |
| `0x00418E10` | Sam exec 0x70020 | 145 |  | unit `0xA8`, as `0x7001C` | documented |
| `0x00418EF0` | Raiden: Sam QTE follow (first QTE) | 636 |  | Raiden's side of Sam's QTE: with Sam found, his step chain advances by Sam's result `+0x10C0` / `+0x1110` at each motion end (2 → 3, 4 → 5 / 9 / 0xB, 6 → 0x15 / 9 / 0xD, 8 → 9 / 0xF, 10 → 0x11 / 0x13, 0x16 → 0x17 / 0xB, 0x18 → 7 / 0xD); steps 0xC / 0xE / 0x10 end with vt+0x388, the camera reset `0x00DC1270` and vt+0x30C(100); 0x12 / 0x14 end; Sam lost → vt+0x388 | documented |
| `0x00419560` | Raiden: Sam QTE follow (second QTE) | 763 |  | the same pattern for the longer QTE: steps 2..0x2D advance at motion ends while Sam's `+0x13E0` / `+0x10C0` hold; step 0x10 branches by Sam's action (`0x70014` → 0x11, `0x7001B` → 0x1E, `0x7001F` → 0x26); without global flag 6 the QTE ends (vt+0x388); a step change clears Sam's `+0x13C4` | documented |
| `0x00419E00` | Sam: pending camera shake | 51 |  | when `+0x13AC` is set, a shake (`0x00A8C9B0(0, 6, 20.0, 1.0)`) and the flag cleared | documented |
| `0x0041A2D0` | Sam exec 0x200005: paired event | 471 |  | unit `0x10E` (non-looping); after 100 frames step 2: an optional hold `+0x1394` until frame `+0x920`, then the motion is played backwards from `+0x920` one frame a frame; Raiden (`+0xA84`) is placed by the paired transform: yaw + the motion's, position = Sam + rotated offset | translated |
| `0x0041A4D0` | Sam: paired event step hook | 93 |  | in step 3 of `0x200006` → step 4; of `0x200007` → step 0xC | translated |
| `0x0041B200` | Sam: sword lost / picked-up music | 62 |  | first call posts `bgm_Samuel_Stage6_Sword_Lost`, the second `..._Sword_Pickedup` (`+0x14B8` counts) | documented |
| `0x0041B240` | Sam: finish music | 94 |  | `+0x14BA`: 0 → `bgm_Samuel_Stage6_Finish_etaer1` (→ 2), 1 → `..._Finish_failed` (→ 0), 2 → `..._Finish_succeeded` (→ 3) | documented |
| `0x0041B630` | Sam exec 0x30018 | 97 |  | unit `0x5A`, root motion | documented |
| `0x0041B760` | Sam: battle parameter by difficulty | 142 |  | reads parameter `n` from the parameter table `+0x754` through the slot of the current difficulty (`0x00AC4780`: 0 → +0x5C, 2 → +0x64, 3 → +0x6C, 4 → +0x74, else +0x24) and truncates it | documented |
| `0x0041BA60` | Sam: idle loop unit | 44 |  | plays unit `0xD5` looping (flags `0x8000010`) with no blend | translated |
| `0x0041BAB0` | Sam: random damage by Raiden's life | 97 |  | picks battle parameter pairs by Raiden's hit points (`0x00A8EEA0`): below `+0x12B8` (0x4E, 0x52), below `+0x12B4` (0x4D, 0x51), else (0x4C, 0x50), and draws a random value between them (`0x00DDE2A0`) | documented |
| `0x0041C0D0` | Sam exec 0x80007 | 185 |  | unit `0xB3`, root motion; turns toward the target (rate 0.8, max 20°) | documented |
| `0x0041C500` | Sam: eye blink / glance timer | 228 |  | motion flags 0x3B / 0x3C force states 3 / 6 with 30..50 frames; otherwise below state 8 the timer `+0x14B4` counts down by dt and at 0 sets state 4 with 60..120 frames | documented |
| `0x0041C610` | Sam: pause his two attachments | 93 |  | for the attached objects `+0xF80` / `+0xF84` (when `+0x1060` is set) calls their vt+0x48 | translated |
| `0x0041C670` | Sam: resume his two attachments | 93 |  | same with vt+0x50 | translated |
| `0x0041C6D0` | Sam: hide his two attachments | 93 |  | same with vt+0x54 | translated |
| `0x0041C730` | Sam: play a unit on the attachment `+0xF84` | 100 |  | unit `n` with a 1-frame blend, non-looping unless asked | documented |
| `0x0041C810` | Sam vt+0x10C | 24 | Em0020[10c] | for object `0x20026` returns the attachment `+0xF7C`, else 0 | documented |

### Engine helpers (0x0041Cxxx)

| Address | Name | Bytes | Owner (vtable slot) | What it does | Status |
|---|---|---|---|---|---|
| `0x0041CC40` | sound source: set three volumes | 34 |  | after the sound system check stores one value in `+0xE4` / `+0xE8` / `+0xEC` | documented |
| `0x0041CD00` | name copy (32 chars) | 27 |  | copies a name into `+0x394` (31 characters max) | documented |
| `0x0041CDB0` | set a vec4 at `+0x120` | 44 |  | copies four floats to `+0x120..+0x12C` | documented |
| `0x0041FEE0` | bullet description constructor | 33 |  | runs the three description defaults (`0x004105D0`, `0x00410710`, `0x0041CF30`) | documented |
| `0x00420AA0` | hit list free | 43 |  | frees the list's buffer (when owned) and clears count / capacity | documented |
| `0x00420AD0` | vec3 list push | 72 |  | appends a 12-byte vector when there is room and returns its slot (else the first slot) | documented |
| `0x00420B20` | contact point collector reset | 17 | CharacterControlPointCollectorEm0111[8] CharacterControlPointCollector[8] … | `+0x14` = 0, `+4` = the "no hit" distance `DAT_0163D07C` (vt+8 of the `CharacterControlPointCollector` family) | middleware |
| `0x00422440` | three-point arc path | 1287 |  | builds a 3-segment curve from a start to an end point (`0x0041C8E0` list of 8): the middle control point rises by a third of the distance clamped to [min, max] (higher when the end is more than 5 m below), the tangents a sixth of the span, then hands the points to the curve builder `0x00A5E090` (the leap / dash spline) | translated |

### Sam (`Em0020`): set-up, thinks and the QTE

| Address | Name | Bytes | Owner (vtable slot) | What it does | Status |
|---|---|---|---|---|---|
| `0x0041D070` | Sam: look-at limits | 401 |  | head node (bone set 4): yaw +6° / −10°, pitch ±20°, rate 0.1; spine (set 5): ±10°; the three helper bones `0x7A0`..`0x7A2` get flag 0x80 (driven by IK) | translated |
| `0x0041D210` | Sam vt+0x264: placement | 267 | Em0020[264] | copies the set record's position / yaw, `+0x1068` = its mode; mode 1 starts the paired event `0x200002` and stops the attached voice / effect; in R-00's named sub-phase (`DAT_0163D100`) starts past the finish (`+0x1200` / `+0x1208` = 1, `+0x1414` = 200, wall bound 5.0, clock 0); record kind 2 also sets `+0x121C` | translated |
| `0x0041D5B0` | Sam vt+0x104: pre-draw | 48 | Em0020[104] | base, look-at targets (`0x00417250`), and the sheath attachment `+0xF7C`'s vt+0x104 | translated |
| `0x0041D5E0` | Sam vt+0x54: hide | 16 | Em0020[54] | base hide and his attachments hidden (`0x0041C6D0`) | translated |
| `0x0041D610` | Sam vt+0x248: camera targets | 152 | Em0020[248] | registers the targets of the event camera: his model (or the scene's), the blade `+0xF88` as 1, the scabbard `+0xF84` as 2, Raiden `+0xA84` as 5 and Raiden's attachment `+0x1190` as 6 | translated |
| `0x0041D6B0` | Sam vt+0x14C: blockable hit | 70 | Em0020[14c] | true for hit kinds 9 / 10 / 11 when the attacker's `+0x4C0` bit 0x10 is set | documented |
| `0x0041D700` | Sam vt+0x17C: can grab Raiden | 76 | Em0020[17c] | motion flag 0x32 and Raiden (`+0xA84`) not in a state his vt+0x1FC refuses | translated |
| `0x0041D750` | Sam: Raiden's motion speed factor | 112 |  | 1.0 unless Raiden is in action 0x51 / 0x5D / 0x69 (then 1.3..1.5 at random); 0 without Raiden | documented |
| `0x0041D7C0` | Sam think 0x10002 | 30 |  | within 4 m (distance² ≤ 16) → the battle wait `0x20000` | documented |
| `0x0041D8B0` | Sam: action family hook | 102 |  | for families other than idle / battle wait / guard-break clears `+0x1098` and sets `+0x10B4`; else clears `+0x10B4` (the attack-family flag-4 test is dead code) | documented |
| `0x0041D920` | Sam: actions that keep the finish pending | 87 |  | outside the duel: `0x30020`, `0x30021`, `0x10006`, `0x3002A`, `0x30025`; outside R-00 also while `+0x10E4` runs | documented |
| `0x0041D980` | Sam: datsu target (re)register | 182 |  | when the target slot `+0x1378` is free: a target on bone `0x507`, size 20 / 5 (`0x00405140`) registered with the target list (`0x00C5ABE0`) and enabled | translated |
| `0x0041DC50` | Sam: R-00 request hook | 239 |  | before a request in R-00: `0x200000` pins him to (−0.185, 1.737, −67..−50); other actions not in `0x0041D920`'s list clear `+0x1218`; resets `+0x1214`, the family hook, the same-action repeat counter `+0x108C`, the Zandatsu flag (vt+0x1D4(0)), `+0x1380` = 1.0, vt+0x314, the voice, `+0x10BC` and vt+0x1F8(0) | translated |
| `0x0041DE60` | Sam exec 0x200002: sheathe pose | 222 |  | unit `0x108`, the sword plays unit `0x1B` in sync (its frame follows Sam's) | translated |
| `0x0041E8D0` | Sam think 0x200003: hand cut-face effect | 359 |  | once: an attack description (kind 100, 0xF, 0x96, 2) and a bullet-like hit object (`0x00D7DEA0` kind 10) on bone `0x701`: size 2.0 / 5.0 before frame 10, 1.0 / 0.2 after, offset (0, −0.5, 0); stored in `+0xF98` | translated |
| `0x0041EC40` | Sam: hit points from battle parameters | 545 |  | in R-00 requests `0x10006` and sets 3000 / 3000 hit points; elsewhere the datsu target (bone `0x507`, 10 / 0.5), hit points from parameter 0x40 by difficulty, thresholds 0x44 / 0x47 / 0x45 / 0x46 (percent of max) into `+0x12B4..+0x12C0`, `+0x12C4` = 0x48, `+0x12D0` = 0x4A | translated |
| `0x0041F350` | Sam think 0x30025: ground check | 286 |  | once: an attack object on his model (`0x00D7DEA0` kind 10) sized 3.8 / 0.65 at (0, 0, 1) (the 0.65 at `0x0163CD88` sits where Ghidra labels a string `Bm0423_GroundCheck`) | translated |
| `0x0041F470` | Sam: near cancel to step 0 | 53 |  | within 2.5 m (distance² ≤ 6.25) with motion flag 0xF: clears the action's done flag and restarts at step 0 | documented |
| `0x0041F4B0` | Sam think 0x30001 | 65 |  | as `0x0041F470` once the step is past 0 | documented |
| `0x0041F500` | Sam think 0x3000C | 246 |  | below a tenth of his hit points with motion flag 10: a shock wave (`0x00C593A0`: 3.2 / 3.0 at (0, −0.5, 3), kind 0x1B / 9, push 0.8 / 0.4) and a camera shake on Raiden (3.0, 0.05); then the ground check | translated |
| `0x0041F620` | Sam: hit accepted | 77 |  | refuses kind 0x4F; accepts unless motion flag 0x10 and the hit count `0x0041BB20` ≤ `+0x10CC`; then only with flag 0x37 and not kind 0x2F | documented |
| `0x0041F670` | Sam: dodge request | 99 |  | with an argument clears `+0x10E4`, sets `+0x12C8` and dodges left / right at random (`0x0041BE30(0x80001 / 0x80002)`); else `+0x12C8` = 0 | documented |
| `0x0041F750` | Sam: the sheath / scabbard object's motions | 813 |  | drives the attachment `+0xF7C` (`em0026`) by state `+0x14B2`: `0000`, `0001`, `0010`, `0002`, `0080`..`0082`, `a600` → `a6f0`, `a6f2`, each played once (blend 10 frames from 0, else 1) then back to state 0; the blink timer `0x0041C500` sets the states | documented |
| `0x00420150` | Sam vt+0x44: shutdown | 342 | Em0020[44] | stops voice / effects (`0x00EAA6E0`), frees the event voice `+0x7B0`, clears the BGM ids, unregisters from the game work (`0x00C1CF50` / `0x00C1D1C0`), frees the hit list `+0x118C`, the four effect slots, base shutdown | translated |
| `0x004202B0` | Sam vt+0x19C: hit receive | 179 | Em0020[19c] | copies the hit's matrix and point; hits without a part (`+0x84` = −1) go to vt+0x1AC with the attacker, else vt+0x1A8 | translated |
| `0x00420370` | Sam: distance band (outside R-00) | 282 |  | in R-00 → `0x0041DD40`; else bands by Raiden's distance² `+0xA8C`: 0 within 10 (20 before `+0x1370`), 1 to 50, 2 beyond; the out-of-reach counter `+0x10AC`; `+0x10A4` / `+0x10A8` count frames near / far | documented |
| `0x00420530` | Sam: request hook (outside R-00) | 426 |  | in R-00 → `0x0041DC50`; entering the battle wait from another family arms `+0x137C` = 150..190 frames; an attack → damage arms `+0x10E4` = 150; resets `+0x12C8`; the family hook; the attack timer `+0x10CC` cleared for attacks (or dodges with `+0x1370`); repeat counter, Zandatsu flag, rate, voice, vt+0x1F8; leaving `0x30025` sets `+0x1390` | translated |
| `0x004206E0` | Sam: throw a slash wave | 682 |  | an attack description from his yaw (`0x00416E30`: offset + argument point, speed 2.0, life 120, kind 0x2B, flags `0x42002000` / `0x2000000`, attack 0xCF / 100 / 0x96 / 0xF / 2) fired through the bullet manager (`0x00AD3BE0`); when it is the slash-wave type it is aimed half way to Raiden (`0x00602820` / `0x00601C30`) | partial |
| `0x00421570` | Sam: Raiden in this frame's hits | 116 |  | scans the hit list `+0x118C`; `+0x10D4` = 1 when one came from Raiden (`0x10010`) | documented |
| `0x00421A00` | Sam think 0x10003 | 61 |  | step > 0 and within 9 m → the dash `0x3001A`, `+0x1380` = 1.0 | documented |
| `0x00422050` | Sam exec 0x20002: turn round | 558 |  | unit `0x2E` → `0x27` (120-frame hold) → `0x2F` → `SetWait`; turns toward Raiden (0.1, 5°); during the hold in R-00 → step 4, elsewhere a big turn (`0x20003` / `0x20004`) at random | translated |
| `0x004222A0` | Sam exec 0x30019: thrown recoil | 363 |  | motion flag 0x38 hands Raiden a reaction (parameter 0x2A in R-00, 0x2B elsewhere, vt+0x30C); step 0: in R-00 faces 0 or π by `+0x58` vs −62 (before the finish) / by its sign (after), unit `0x5C` (2 frames); end → guard stance (`+0x1370`) or battle wait | translated |
| `0x00422410` | Sam vt+0x34C: SetWait | 46 | Em0020[34c] | idle `0x10000` when fight 2 is over (`0x0041DBB0`), else the battle wait | documented |
| `0x004229C0` | Sam: leap along the arc | 1017 |  | sub-step `+0x1100`: take-off (unit 0xD / 0x12), rise, the arc from `0x00422440` (3.0 / 0.5) followed at speed 0.49 a frame (`0x00A581B0`) with the yaw along the path, landing units 0xF / 0x14 and 0x10 / 0x15 (2 frames); gravity 9.8 / (rate × 60) × 5 applied before the arc; returns true at the end | translated |
| `0x00422DB9` | Sam: leap landing (tail) | 156 |  | the landing step of `0x004229C0` (units 0x10 / 0x15, Zandatsu flag off, speed 0) | translated |
| `0x004231F0` | Sam think 0x70000 | 47 |  | step 2 at its end → `0x7000C` | documented |
| `0x00423220` | Sam think 0x70001: QTE input | 341 |  | from step 1: motion flag 0x33 starts the QTE camera (helper 6 on him, `0x00E00B40(0x20020)`, `+0x13AC`); flag 0x30 opens the window (`+0x10C4`); the pad's buttons `DAT_01B7B914` 0xB0 → failed (`+0x10BC`, `+0x10C0` = 0), 0x40 → success; at the end: success → `0x70002` (2 in 3) or `0x70004`, no input → `0x70005` | documented |
| `0x00423380` | Sam think 0x70002 | 377 |  | as `0x70001`; success → `0x70004` when `+0x58` within ±2, else `0x7000A`; none → `0x70006` | documented |
| `0x00423500` | Sam think 0x70003 | 303 |  | as `0x70001`; success → `0x70004`; none → `0x70007` | documented |
| `0x00423630` | Sam think 0x70004 | 198 |  | window on flag 0x31 (QTE slow flags `DAT_01DC1300` / `DAT_01DC12FC` set); buttons 0x70 → fail, 0x80 → success; success → `0x70008`, else `0x70009` | documented |
| `0x00423700` | Sam think 0x70005 | 80 |  | at the end → hop back `0x80003`, the QTE camera released | documented |
| `0x00423750` | Sam exec 0x70005 | 222 |  | QTE camera on, unit `0x89` | documented |
| `0x00423830` | Sam think 0x70006 | 80 |  | at the end → battle wait, camera released | documented |
| `0x00423880` | Sam exec 0x70006 | 222 |  | QTE camera on, unit `0x8B` | documented |
| `0x00423960` | Sam think 0x70007 | 80 |  | at the end → battle wait, camera released | documented |
| `0x004239B0` | Sam exec 0x70007 | 222 |  | QTE camera on, unit `0x8D` | documented |
| `0x00423A90` | Sam think 0x70008 | 52 |  | at the end: vt+0x30C(100) on himself and the hop back | documented |
| `0x00423AD0` | Sam think 0x70009 | 36 |  | at the end → battle wait | documented |
| `0x00423B00` | Sam think 0x7000A | 354 |  | as `0x70001` (success needs `DAT_01B7B910` bit 0x10000 too); at the end yaw += 90°; success → `0x7000B`, none → `0x70005` | documented |
| `0x00423C70` | Sam think 0x7000B | 303 |  | as `0x70001`; success → `0x70003`, none → `0x70006` | documented |
| `0x00423DA0` | Sam exec 0x7000C | 166 |  | unit `0x93` (length into `+0x13D0`), then `0x7000D` | documented |
| `0x00423E50` | Sam exec 0x7000E | 298 |  | releases the QTE camera; unit `0x95`; while `+0x13E0` the playback rate `+0x11C8` = length ratio; → `0x7000F` | documented |
| `0x00423F80` | Sam exec 0x7000F | 166 |  | unit `0x96` → `0x70010` | documented |
| `0x00424030` | Sam exec 0x70011 | 264 |  | unit `0x98` (rate as `0x7000E`) → `0x70012` | documented |
| `0x00424140` | Sam exec 0x70012 | 166 |  | unit `0x99` → `0x70013` | documented |
| `0x004241F0` | Sam exec 0x70014 | 254 |  | unit `0x9B` (rate) → `0x70015` | documented |
| `0x004242F0` | Sam exec 0x70015 | 166 |  | unit `0x9C` → `0x70016` | documented |
| `0x004243A0` | Sam exec 0x70017 | 166 |  | unit `0x9E` → `0x70018` | documented |
| `0x00424450` | Sam exec 0x70018 | 166 |  | unit `0x9F` → `0x70019` | documented |
| `0x00424500` | Sam exec 0x70019 | 166 |  | unit `0xA0` → `0x7001A` | documented |
| `0x004245B0` | Sam exec 0x7001A | 166 |  | unit `0xA1` → hop back `0x80003` | documented |
| `0x00424660` | Sam exec 0x7001B | 225 |  | unit `0xA3`; step 1 resets the world slow (`0x00A92F90`) and sets the sound pitch 1.2 (`0x00E36720`); → `0x7001C` | documented |
| `0x00424750` | Sam exec 0x7001D | 254 |  | unit `0xA5` (rate) → `0x7001E` | documented |
| `0x00424850` | Sam exec 0x7001E | 166 |  | unit `0xA6` → `0x70010` | documented |
| `0x00424900` | Sam exec 0x7001F | 180 |  | unit `0xA7`, `+0x13E0` cleared → `0x70020` | documented |
| `0x004249C0` | Sam exec 0x70021 | 254 |  | unit `0xA9` (rate) → `0x70022` | documented |
| `0x00424AC0` | Sam exec 0x70022 | 166 |  | unit `0xAA` → `0x70010` | documented |
| `0x00424B70` | Sam exec 0x200000: event sequence | 934 |  | units `0xFA`..`0x100` one after the other (flags `0x8038000`), a 0.12 world slow from `0xFF` until its frame 10; → `0x200001` | documented |
| `0x00424F50` | Sam exec 0x200001: event sequence 2 | 639 |  | stays on object `0xD00A8`'s position / rotation (until step 9); units `0x102`..`0x106` by direct id; during `0x103` / `0x105` `+0x1204` is 0 (no collision); → idle `0x10000`, `+0x13EC` = 1 | documented |
| `0x00425200` | Sam: QTE abort | 104 |  | sets `+0x13E4` / `+0x13E0` / `+0x10BC`, clears `+0x10C0`, the battle wait, releases the QTE camera (shake 6, 20.0) | documented |
| `0x004254E0` | Sam exec 0x200003: sword lost | 322 |  | unit `0x10B`; sword music (`0x0041B200`); faces Raiden; the sword `+0xF88` is re-linked to bone `0xFFE` of his model (slot 0x12); scabbard state 0xE; at the end the guard stance `0x10008` and the link removed | documented |
| `0x00425630` | Sam exec 0x200004 | 301 |  | unit `0x10D`, then `0x200005`; Raiden placed by the paired transform as in `0x200005` | translated |

### Sam (`Em0020`): events, attacks, reactions (0x00425xxx..0x0042Fxxx)
Outside R-00 (`DAT_018B9174 - 0xA00 ≥ 0x100`) Sam has a beatable fight with hit-point thresholds (`+0x12B4` / `+0x12B8`, parameters 0x44 / 0x47), damaged-body meshes and guard breaks (`0x1000xx`); those branches are documented with the R-00 ones they share code with.

| Address | Name | Bytes | Owner (vtable slot) | What it does | Status |
|---|---|---|---|---|---|
| `0x00425760` | Sam think 0x200005: struggle | 647 |  | in step 2 with Raiden: the X mash prompt (`0x00CBC8F0(0x1000)`); each press (Raiden `+0xCFC` bit 0x40) spawns a hit effect at Raiden's attachment `+0x1190` bone 0 + 0.5 m (EST 0x88 on Sam), `+0x920` += 10 frames and `+0x1394` set; at the motion end → `0x200006`; past 2000 frames of struggle (`+0x924`) or with `+0x920` ≤ 0 → `0x200007` | partial |
| `0x004259F0` | Sam exec 0x200008: the finish | 1158 |  | unit `0x11D` (finish music `0x0041B240`, datsu target `0x0041D980`, scabbard state 0x10) → unit `0xD1` with the datsu target armed (10.0) and flags 6 / 1 cleared on Raiden; counts frames Raiden holds the Zandatsu (`0x00A8E520`, `+0x95C`); at the end the target is disarmed, global flags `0x42000000` cleared, battle wait and the failed-finish music; step 5 (Raiden in action 0xF6 not slowed): flags `0x42000000` set, unit `0x120`, vt+0x344(0xB, 1, 1) (death), units `0x121`..`0x123`, the event voice stopped | translated |
| `0x00425EB0` | Sam vt+0x128: build his attack collisions | 2166 | Em0020[128] | for each attack record of the current motion (`0x00A96130` count, `AttackTrack` entries): its bone's matrix (or his root), the record's offset / rotation (Z / Y / X, mirrored for mirrored units), shape by kind (`+3`: 7..12 copy the full matrix), the collision object from vt+0x130 gets part `+0x80` / `+0x82`, the hit normal angle, the matrix; shape 3 records feed every collision of the list with the attack id, power (vt+0x270), group `+0x760` + level | documented |
| `0x004268F0` | Sam: pick a far attack (outside R-00) | 224 |  | first time: `0x30024` (+1 below the `+0x12B8` threshold); then by a 0..10 draw: dash `0x3001A` (or the rush `0x30025` variant), rush `0x30007`, `0x3000A` when not far, `0x30025` at random below the threshold; `+0x13A8` = 1 | documented |
| `0x00426A00` | Sam: pick a near attack (outside R-00) | 263 |  | 0..8 (0..7 above the threshold): slashes `0x30003`..`0x30006`, rush `0x30007`, combo `0x3000A`, `0x3001E`, or `0x30025` | documented |
| `0x00426B30` | Sam exec 0x30000 | 235 |  | unit `0x39`, turning to Raiden on motion flag 0 (0.2, 5°) → battle wait | documented |
| `0x00426C20` | Sam exec 0x30001 | 264 |  | unit `0x3A`, same | documented |
| `0x00426D30` | Sam exec 0x30002 | 235 |  | unit `0x3B`, same | documented |
| `0x00428880` | Sam exec 0x3001B: leap at Raiden | 1153 |  | faces Raiden, unit `0xD`, the arc (`0x00422440`, 4.0 / 2.5) to Raiden's position with the speed from `0x00418220`, unit `0xE` along it until half way (Zandatsu flag on), the slash unit `0x7D` then units 0xF / 0x10 until he lands (vt+0x320 ground test at 4 cm), → battle wait | translated |
| `0x00428D30` | Sam exec 0x3001C | 430 |  | motion flag 0x38 hands Raiden reaction parameter 0x1E (R-00) / 0x1F (else; flag 10 overrides with a computed value); global flag `0x2000000` while the unit `0x71` plays (the sword plays `0x19` in sync) → battle wait | translated |
| `0x00428FD0` | Sam exec 0x3001F | 146 |  | unit `0x6F` → battle wait | documented |
| `0x00429070` | Sam think 0x30020 | 36 |  | outside R-00 → battle wait at once | documented |
| `0x004290A0` | Sam exec 0x30020: wall-run jump attack (outside R-00 / not in the duel) | 3108 |  | picks one of two wall points `+0x1240` / `+0x1250` by the camera's yaw (behind: the first, front: the second; side → battle wait), leaps there (`0x004229C0`), runs up (units 0x1B / 5), waits 20..60 frames (unit 4), dives at Raiden: the target 1 m short of him (z clamped to −41..−78 ± 2), ground found with the ray `em0020_Jump_Attack`, arc 2.5 / 2.0, units `0x6A` / `0x6B` along it, the landing `0x6C` (mirrored) with a pause flag → `0x10006` | translated |
| `0x0042A770` | Sam exec 0x30023: slash waves | 637 |  | units `0x45` → `0x46` → `0x47` with the sword's units 0xF / 0x10 / 0x11; past frame 22 one slash wave (`0x004206E0`) with a small random spread → battle wait | translated |
| `0x0042AA10` | Sam exec 0x30024: four slash waves | 788 |  | as `0x30023`, four waves (the first straight, the rest ±0.1 / 0.02..0.1 / 0.5..0.8 random) aimed at Raiden | translated |
| `0x0042AD40` | Sam exec 0x30025: the rush (outside R-00) | 2669 |  | unit `0x41` (sword `0xC`); up to three dashes: QTE camera, faces 0.5 m beside Raiden, unit `0x37` with the root motion sped up to reach him (≤ 2×), until 30 frames or close; then the slash `0x7F` (or `0x80` on the third) gliding at 0.7 decaying 0.95 a frame (0.25 × 0.98 before frame 17), turning 0.8 / 5°; repeats via `0x30025`; the third ends: `+0x10E4` = 90, `+0x1390`, the effect slot `+0xF98` cleared, `0x10006` | translated |
| `0x0042B7E0` | Sam think 0x3000E | 47 |  | within 9 m in step 2 → `0x3000C` | documented |
| `0x0042B810` | Sam exec 0x3000E | 454 |  | unit `0x41` (sword `0xC`), then `0x19` (sword 4) → battle wait, rate 1.0; turning on flag 0 (0.8, 20°) | translated |
| `0x0042B9F0` | Sam exec 0x30026 | 240 |  | unit `0x84` → battle wait, turning on flag 0 | documented |
| `0x0042BAE0` | Sam exec 0x40009: knocked flying | 546 |  | unit `0xDE` (2 frames) with a 0.25 speed and 15-frame air time, landing `0xDF` (ground at 4 cm), `0xE0`; then `0x30026` within 3 m, else `0x1000C` | translated |
| `0x0042BD20` | Sam exec 0x4000A | 221 |  | unit `0xEC`, speed 0.08, 9 frames of air → `0x40009` step 2 | documented |
| `0x0042BE00` | Sam: guard-break gauge | 418 |  | unless invulnerable (vt+0x1FC): `+0x10D8` −= damage; at a third of `+0x12CC` he steps back 0.5 m and a guard break `0x100004`..`0x100007` by the current `0x100000`..`0x100003`; at 0: Raiden shaken (20.0, 0.05), `0x4000C`, `+0x10E4` = 280, his own vt+0x30C(`+0x12C4`) (his damage), gauge refilled, `+0x10E8` set | translated |
| `0x0042BFC0` | Sam exec 0x4000C: stunned | 420 |  | units `0xF2` → `0xF3` held while `+0x10E4` runs → `0xF4` → battle wait | translated |
| `0x0042C220` | Sam exec 0x40014 | 149 |  | unit `0xD0` → battle wait | documented |
| `0x0042C2C0` | Sam exec 0x40015 | 149 |  | unit `0xD1` → battle wait | documented |
| `0x0042C360` | Sam exec 0x4000B | 149 |  | unit `0xEE` → battle wait | documented |
| `0x0042C400` | Sam exec 0x40016 | 171 |  | hit-stop style shake (`+0x824` = 4, `+0x828` = 120), unit `0xF6` → battle wait | documented |
| `0x0042C4B0` | Sam exec 0x40017 | 170 |  | unit `0xF7` → `0x40011` after the finish (`+0x1370`), else battle wait | documented |
| `0x0042C560` | Sam vt+0x30C: take damage | 474 | Em0020[30c] | outside R-00: damage applied (`0x00A8EE30`) keeping 1 hit point; crossing `+0x12B4` → `0x80006` (`+0xDC0` = 2), below `+0x12B8` the `_dam1` meshes appear (R / L body at thirds of the range, C body at half of `+0x12B8`) | translated |
| `0x0042C740` | Sam: Zandatsu opened | 179 |  | with Raiden: Raiden's slow (`0x00B85350`: 90 frames at 0.01), the datsu target armed, `0x40014`, `+0x10E8` = 1 | translated |
| `0x0042C800` | Sam: guard-break follow-up pick | 450 |  | when `+0x1098` ≥ 2 (and a chance `+0x14DC` / count `+0x14E0` outside R-00): by a 0..7 draw and his side `+0x1104`: dodge `0x80001` / `0x80002`, `0x30012` / `0x30013`, `0x3001E`; `+0x10A4` below 400 requests the side attacks, from 400 they go through the dodge chooser; past `+0x1414` frames near the wall run `0x30020`; else `0x10000E` | translated |
| `0x0042CA40` | Sam: guard by Raiden's side | 392 |  | with Raiden attacking (`0x00B7D050`): the angle of Raiden's blade (`0x00A8EC30`) relative to his yaw picks the guard `0x100000` (−90..0 or −180..−90) or `0x100001` (0..180); else `0x100008` | documented |
| `0x0042CBD0` | Sam: guard follow-up once | 25 |  | the first frame of a guard runs `0x0042C800` (`+0x940`) | documented |
| `0x0042CBF0` | Sam exec 0x100000 | 159 |  | guard unit `0xB5` → battle wait (`+0x940` cleared) | documented |
| `0x0042CC90` | Sam think 0x100001 | 25 |  | the guard follow-up once | documented |
| `0x0042CCB0` | Sam exec 0x100001 | 159 |  | guard unit `0xB6` → battle wait | documented |
| `0x0042CD50` | Sam think 0x100002 | 25 |  | the guard follow-up once | documented |
| `0x0042CD70` | Sam exec 0x100002 | 159 |  | guard unit `0xB7` → battle wait | documented |
| `0x0042CE10` | Sam think 0x100003 | 25 |  | the guard follow-up once | documented |
| `0x0042CE30` | Sam exec 0x100003 | 159 |  | guard unit `0xB8` → battle wait | documented |
| `0x0042CED0` | Sam think 0x100004 | 25 |  | the guard follow-up once | documented |
| `0x0042CEF0` | Sam exec 0x100004 | 159 |  | guard break unit `0xBA` → battle wait | documented |
| `0x0042CF90` | Sam think 0x100005 | 25 |  | the guard follow-up once | documented |
| `0x0042CFB0` | Sam exec 0x100005 | 159 |  | guard break unit `0xBB` → battle wait | documented |
| `0x0042D050` | Sam think 0x100006 | 25 |  | the guard follow-up once | documented |
| `0x0042D070` | Sam exec 0x100006 | 159 |  | guard break unit `0xBC` → battle wait | documented |
| `0x0042D110` | Sam think 0x100007 | 25 |  | the guard follow-up once | documented |
| `0x0042D130` | Sam exec 0x100007 | 159 |  | guard break unit `0xBD` → battle wait | documented |
| `0x0042D1D0` | Sam think 0x100008 | 25 |  | the guard follow-up once | documented |
| `0x0042D1F0` | Sam exec 0x100008 | 159 |  | guard unit `0xC7` → battle wait | documented |
| `0x0042D290` | Sam think 0x100009 | 25 |  | the guard follow-up once | documented |
| `0x0042D2B0` | Sam exec 0x100009 | 159 |  | guard unit `0xC8` → battle wait | documented |
| `0x0042D350` | Sam think 0x10000A | 25 |  | the guard follow-up once | documented |
| `0x0042D370` | Sam exec 0x10000A | 159 |  | guard unit `0xC9` → battle wait | documented |
| `0x0042D410` | Sam think 0x10000B | 25 |  | the guard follow-up once | documented |
| `0x0042D430` | Sam exec 0x10000B | 159 |  | guard unit `0xCA` → battle wait | documented |
| `0x0042D4D0` | Sam think 0x10000C | 25 |  | the guard follow-up once | documented |
| `0x0042D4F0` | Sam exec 0x10000C | 159 |  | guard unit `0xCB` → battle wait | documented |
| `0x0042D590` | Sam exec 0x10000D | 149 |  | unit `0xCD` → battle wait | documented |
| `0x0042D630` | Sam exec 0x10000E: guard stance | 782 |  | unit `0xB2` (or flag 4) → `0xBF` (30..60 frames hold, random 5..10 × 6) → `0xC0` held; a hit in it (`+0x1400`) → the counter `0x3001C`; time out → `0xC1` → battle wait; turning (0.2, 5°) | documented |
| `0x0042D970` | Sam: dodge chooser (R-00 wrapper) | 515 |  | outside R-00 → `0x0041BE30`; in R-00: one in 11 with the camera's yaw within −160..−20° (not the duel) → wall leap `0x30021`; all four probes blocked → cornered `0x80005`; the four step directions `0x30010`..`0x30013` swapped for an open side by the probes `0x004170E0`..`0x004171A0` | documented |
| `0x0042DFF0` | Sam exec 0x80004 | 440 |  | units `0x52` → `0x53` (sliding 5× his facing a frame, turning 0.8 / 20°) → `0x54` → battle wait | translated |
| `0x0042E3D0` | Sam think 0x80006 | 544 |  | first frame: the side `+0x10A0` from `+0x1104` corrected by the probes (both front blocked → the other side; three blocked → side 2 and step 6); with the two side probes and `0x00417120` open → battle wait | translated |
| `0x0042E970` | Sam think 0x80007 | 96 |  | after step 0 at the motion end: a taunt `0x10001` when `+0x122C` > 1 (`+0x1220` set), else idle | documented |
| `0x0042EBC0` | Sam think 0x10009: counter on Raiden's attack | 82 |  | within 50° (`+0xAA0` < 0.8727 rad) with Raiden attacking (`0x00AC8120`) in actions 0x7C..0x86 (not 0x81) → counter `0x30029` | documented |
| `0x0042EC30` | Sam exec 0x10009 | 131 |  | unit `0x127` until flag 4 → guard stance `0x10008` | documented |
| `0x0042ECC0` | Sam think 0x20006 | 290 |  | the same counter test; in step 3 the counter choice `0x0042E9D0` (first time, then 2 in 4 at the motion end); with `+0x1108` = 2 a big turn `0x20008` / `0x20009`; turning (0.1, 4°) | documented |
| `0x0042EE00` | Sam exec 0x20006 | 350 |  | units `0x129` → `0x12A` (held) → `0x12B` → guard stance | documented |
| `0x0042EF80` | Sam think 0x20007 | 167 |  | the counter test; turning in step 3 | documented |
| `0x0042F040` | Sam exec 0x20007 | 350 |  | units `0x12D` → `0x12E` → `0x12F` → guard stance | documented |

### Sam (`Em0020`): counters, dodges, reactions, update (0x0042F1C0..0x00439C10)

| Address | Name | Bytes | Owner (vtable slot) | What it does | Status |
|---|---|---|---|---|---|
| `0x0042F1C0` | Sam think 0x20008 | 232 |  | the counter test (Raiden attacking in 0x7C..0x86 within 50° → `0x30029`); at the motion end with Raiden within ±90° → guard stance; turning (0.1, 4°) | documented |
| `0x0042F2C0` | Sam exec 0x20008: big turn | 350 |  | units `0x131` → `0x132` → `0x133` → guard stance | documented |
| `0x0042F440` | Sam think 0x20009 | 232 |  | as `0x20008` | documented |
| `0x0042F540` | Sam exec 0x20009 | 350 |  | units `0x135` → `0x136` → `0x137` → guard stance | documented |
| `0x0042F840` | Sam think 0x80008: step chain | 303 |  | in the cancel window (flag 4) with Raiden near (band 0 / 1) and down (`+0xB78`): `0x80009` or `0x8000A` at random, `0x80008` after two repeats of those; else guard stance | documented |
| `0x0042F970` | Sam exec 0x80008 | 249 |  | unit `0x139`; root motion scaled by `+0x13A0` for the first 40 frames; → guard stance; turning (0.8, 20°) | documented |
| `0x0042FA70` | Sam think 0x80009 | 186 |  | in the cancel window with Raiden near and down → `0x80008`; else guard stance | documented |
| `0x0042FB30` | Sam exec 0x80009 | 229 |  | unit `0x13A`, root × `+0x13A0` → guard stance | documented |
| `0x0042FC20` | Sam think 0x8000A | 186 |  | as `0x80009` | documented |
| `0x0042FCE0` | Sam exec 0x8000A | 229 |  | unit `0x13B`, root × `+0x13A0` → guard stance | documented |
| `0x00430940` | Sam exec 0x4000F: knocked flying (2) | 454 |  | units `0x155` (speed 0.25, 15 frames of air) → `0x156` → `0x157` → `0x40012` | documented |
| `0x00430B20` | Sam exec 0x40010 | 196 |  | air: unit `0x159` → `0x4000F` step 2 | documented |
| `0x00430BF0` | Sam exec 0x40011 | 271 |  | units `0x15B` → `0x15C` → `0x40012` | documented |
| `0x00430DB0` | Sam exec 0x10000F | 408 |  | `+0x122C` = 0; units `0x140` → `0x141` (to its end or flag 4) → `0x142` → guard stance | documented |
| `0x00430F60` | Sam: attachments set-up | 848 |  | links `Em0020_HAIR` (`0x20021`, bone 5), `Em0020_SCABBARD` (`0x20024`, bone `0x7F0`, plays `em0024_0000`), `Em0020_BLADE` (`0x30100`, bone `0x700`, slot 0x12, model-bound helper), `Em0020_FACE` (`0x20026`, bones 0..6 and 10 linked one to one; its `+0x518` = Sam), `Em0020_MASK` (`0x20022` in R-00, else `0x20023`, bone 5); resets the effect / push work (`+0xF9C`, `+0x13F0..+0x14AC`: 0.5, 2.5, 0.2) | translated |
| `0x004312B0` | Sam: attachments per frame | 851 |  | hide / show the blade, face, scabbard and hair with his visibility (`+0x4C0` bit 0, vt+0x20 / +0x1C); the blade in the hand (bone `0x700`) or in the scabbard (motion flag 0x34, slot 0x12 on the scabbard); hair update (vt+0x4C); motion flag 0x36 starts the QTE camera, its end releases it (shake 6, 2.0); the scabbard follows his motion frame | translated |
| `0x00431610` | Sam: sword lost request | 142 |  | with Raiden: `0x200003` once (`+0x1384`), the threshold `+0x12B8` lowered to current hit points − `+0x12BC`; `+0x1370` = argument | translated |
| `0x00431700` | Sam: battle state reset | 335 |  | guard gauge `+0x12CC` = parameter 0x41, `+0x10DC` / `+0x10E0` = parameter 0x42, timers −1 / 0, `+0xDC4` = 1200, `+0x13A0` = 2.0; requests `0x10006`; in phase `0x610` an event flag (`0x009C4B00(3)`) | translated |
| `0x00431850` | Sam: may Raiden's hit interrupt | 179 |  | refuses during `0x40008` with flag 4, the finish-pending actions, flags 0x10 / 9 or invulnerability (`0x00A8EF10`); accepts the idle / battle wait or flag 4; a dodge request with `+0x12C8` picks a near attack instead | documented |
| `0x00431910` | Sam: dodge Raiden's swing | 293 |  | when Raiden swings at him (`0x0041D7E0`) and the attack counter allows: in the duel beyond ±60° of Raiden's facing → idle; after damage `0x40000` → `0x80000`, after `0x4000D` → `0x80008`, else the side dodge `0x80001` / `0x80002` (not twice); clears `+0x10B4`, `+0x920`, `+0x924` | documented |
| `0x00431A50` | Sam vt+0x150 | 35 | Em0020[150] | hit kind 0x22 (with a hit) → the finish `0x200008` | documented |
| `0x00431A80` | Sam vt+0x188: grab test | 96 | Em0020[188] | with a target and his grab test (vt+0x17C) → the QTE `0x70000` | translated |
| `0x00431AE0` | Sam vt+0x1A4: attack result | 450 | Em0020[1a4] | R-00 → `0x00422E80`; outside: parried / deflected results (bits 2 / 4 / 8) lead to the recoil `0x40013`, the counter's break `0x4000D`, or a dodge (`0x0041F670`) at low health; counts `+0x1230`; then the Zandatsu check `0x0042C740` | translated |
| `0x00431CB0` | Sam exec 0x1000C | 138 |  | unit `0x1E` → hop back `0x80003` via the chooser | documented |
| `0x00431D40` | Sam exec 0x10007: leap to the walkway | 889 |  | units 0xD → 0xE → 0xF, then the arc (3.0 / 0.5) to (0, 7, −38.6) in R-00's first fight (yaw 0), along it at 1/15 of the path a frame, landing `0x10` → battle wait; gravity 9.8 / (rate × 60) × 3 while airborne | translated |
| `0x004320F0` | Sam: footstep effects | 574 |  | on foot contacts (`+0x598` / `+0x594` or motion flags 0x11 / 0x12): bone 0x12 / 0x16 projected to the ground with the ray `em0020_foot` (1 m up, 5 m down), an attribute effect call (helper 0xC) there | translated |
| `0x00432330` | Sam: battle wait extras | 335 |  | once (`+0x1234`) Raiden's vt+0x354 → `0x10006`; after `+0x1414` frames near, not in an attack, not after the finish, not in the duel and under attack from behind (`0x004180D0`) → wall run `0x30020`; dodges end in idle (`+0x1220`); near → the dodge test `0x00431910` | documented |
| `0x00432570` | Sam think 0x7000D | 292 |  | QTE window (flag 0x30, camera on 0x33): success → `0x7000E` (`+0x13E0`, `+0x1110`), failure / time out → QTE abort `0x00425200` | documented |
| `0x004326A0` | Sam think 0x70010 | 298 |  | same with success → `0x70011` | documented |
| `0x004327D0` | Sam think 0x70013 | 503 |  | success → one of `0x7001B` / `0x7001F` (each once, `+0x13D4` / `+0x13D8`; random 2 / 2, after the finish only `0x70014` when he is beyond ±5 in z) else `0x70014`; failure → abort | documented |
| `0x004329F0` | Sam think 0x70016 | 192 |  | window buttons 0x70 fail / 0x80 succeed → `0x70017`; else abort | documented |
| `0x00432AB0` | Sam think 0x7001C | 284 |  | success needs `DAT_01B7B910` bit 0x20000 → `0x7001D`; else abort | documented |
| `0x00432BD0` | Sam think 0x70020 | 330 |  | success needs bit 0x10000 → `0x70021`; no input → `+0x13E4` / `+0x13E0` and battle wait; failure → abort | documented |
| `0x00432D20` | Sam exec 0x200006: sword struggle won by Raiden | 974 |  | flag 0x38 hurts Sam by 0x32 (his vt+0x30C `0x0042C560`) and shows the damaged C body below two thirds of the range; units `0x115` → `0x116` → `0x11A` (the blade re-linked to his root, slot 0x12) until frame 109 → `0x11B` → sword music, battle wait; Raiden placed by the paired transform; step 8 puts the blade on bone `0x701` and ends `+0x1370` | translated |
| `0x00433120` | Sam exec 0x200007: sword struggle won by Sam | 919 |  | flag 0x38 gives Raiden reaction parameter 0x2F; units `0x110` → `0x111` → `0x11A` → `0x11B` as `0x200006` | translated |
| `0x00433C90` | Sam exec 0x30011 | 307 |  | unit `0xB2` (with `0x00AA4120`), root × `+0x141C`, past frame 18 → the picker; turning (0.4, 5°) | documented |
| `0x00433DE0` | Sam exec 0x30012 | 440 |  | unit `0xAF`, root × `+0x141C`; at flag 4: Raiden within 2 m → the picker, else `0x4F` → battle wait; turning (0.4, 20°) | documented |
| `0x00433FB0` | Sam exec 0x30013 | 440 |  | as `0x30012` with units `0xB0` / `0x50` | documented |
| `0x004341B0` | Sam exec 0x40000: flinch | 190 |  | `+0x6B8` = 1 (hit reaction), unit `0xD4` (2 frames) → a side dodge at random through the chooser | documented |
| `0x00434270` | Sam exec 0x40001 | 231 |  | unit `0xD6`; at its end (R-00, or no Zandatsu window) a side dodge | documented |
| `0x00434360` | Sam exec 0x40002 | 231 |  | unit `0xD7`, as `0x40001` | documented |
| `0x00434450` | Sam exec 0x40003 | 231 |  | unit `0xD8`, as `0x40001` | documented |
| `0x00434540` | Sam exec 0x40004 | 231 |  | unit `0xE2`, as `0x40001` | documented |
| `0x00434630` | Sam exec 0x40005 | 190 |  | unit `0xE3` → a side dodge | documented |
| `0x004346F0` | Sam exec 0x40006 | 190 |  | unit `0xE4` → a side dodge | documented |
| `0x004347B0` | Sam exec 0x40007 | 190 |  | unit `0xE5` → a side dodge | documented |
| `0x00434870` | Sam exec 0x40008: knocked down | 495 |  | unit `0xDA` facing away from Raiden (his yaw + π) → `0xDB` → `0xDC`; in its cancel window within 3 m: Raiden down (`+0xB78`) → `0x20005`, else `0x10000E`; at the end the hop back | documented |
| `0x00434D20` | Sam think 0x80003: after the hop back | 451 |  | in the cancel window (not with `+0x12C8`, not in the duel): R-00 before the finish: a dodge after repeats, else from a dodge family the picker or `0x20005`; elsewhere 0..6: Raiden within 2 m → step `0x30013` / `0x30012` through the chooser, 4 / 5 nothing, else the rush `0x30007`; then the picker | documented |
| `0x00435C70` | Sam vt+0x50: per-frame post | 64 | Em0020[50] | base, attachments resumed, footsteps (unless mode 1), the event voice, `0x00AC8050` | documented |
| `0x00435DC0` | Sam: battle rules (outside R-00) | 1343 |  | the far-from-start flag `+0x1080` (> 60 m from `+0x1070`); once a Raiden lock (`0x00B7EBA0`); datsu target off unless the finish; the cool-down `+0x10E4`; a 1200 / 150-frame cycle `+0xDC4` switches `+0xDC0` 0 / 1 and requests `0x1000A` or `0x80006`; per action family resets the timers; the guard gauge refills after `+0x10DC` frames; after a damage family with the gauge broken → `0x1000A` / the picker / `0x80006` | translated |
| `0x004363C0` | Sam think 0x1000B: draw / battle-wait think | 787 |  | in the duel (R-00) → idle; after the far check `0x00422950`: outside R-00 with `+0x137C` set a big turn; Raiden beyond ±40° (90° outside R-00) → turn `0x20001` (R-00) or big turns by side; within it and `+0x920` out: Raiden down → dash `0x3001A`, else the picker by band (band 1: 4 in 6, band 2: 3 in 4, else the turn); near and under attack → dodge by side, after a dodge the hop back unless a button is held; `+0x920` counts down | documented |
| `0x004375A0` | Sam think 0x20003 | 246 |  | far check; within ±20° (90° outside R-00) in step 3 → step 4; near with attacks counted and Raiden swinging → dodge by side (`0x80000` after damage); at the end the picker | documented |
| `0x004376B0` | Sam think 0x20004 | 246 |  | as `0x20003` (the `0x80000` case through the chooser) | documented |
| `0x00437860` | Sam think 0x1000A | 49 |  | after step 0 in the cancel window with `+0xDC0` 1 / 2 → the picker | documented |
| `0x004378A0` | Sam vt+0x32C: hit intake (outside R-00) | 3972 | Em0020[32c] | skipped while global flags `0x42000000` or `+0x1068` = 1; Raiden within 10 m flags `+0x6EC`; R-00 or the finish → `0x00434F00`; per hit record (`0x004025B0`): Zandatsu cuts (kind 0x2F with a cut plane through the datsu target, `0x00C5FB10`) push him 20 m away from the plane, arm a 150-frame window, Raiden's slow and the finish steps; damage kinds `0x57` / `0x55` / flag 0x8000 knock-backs, `0x20020` launches; guard / break / flinch reactions by action family and the guard gauge (`0x0042BE00`) | documented |
| `0x00439C10` | Sam vt+0x4C: update | 303 | Em0020[4c] | clears `+0x6B8` / `+0x10C4`, base; mode 1 runs think / execute / attachments only; then the R-00 think `0x004377C0` or `0x00435DC0`; Raiden lost during a QTE ends it (Raiden's vt+0x388, idle); think, execute, attachments, look-at, scabbard; outside `0x60000` / `0x200008`: Raiden-hit scan, distance band, progress counters, counters cleared | documented |

### Engine helpers (0x0043Exxx..0x00445xxx)

| Address | Name | Bytes | Owner (vtable slot) | What it does | Status |
|---|---|---|---|---|---|
| `0x00438860` | `hkpAllCdPointCollector` constructor | 39 |  | early-out distance `DAT_0163D07C`, an inline array of 8 points | middleware |
| `0x004388C0` | `hkpAllCdPointCollector` destructor | 77 |  | frees the point array unless inline (0x30 bytes a point) | middleware |
| `0x0043E160` | hit record copy | 302 |  | copies a 0xF8-byte hit record (header, handle, matrices at `+0x40` / `+0xA0`, part ids, flags) | documented |
| `0x0043E890` | `SignalContext` scalar deleting destructor | 31 | SignalContext[4] |  | middleware |
| `0x0043F390` | sound: read a value (2) | 42 |  | `0x00E36A50(a)`, −1.0 without the sound system | documented |
| `0x0043F5B0` | effect stop by owner check | 90 |  | when `+0x798`'s vt+4 accepts the id, stops it (`0x00EAA6E0`) | documented |
| `0x0043FA90` | `+0xDB4` bit 0 set | 19 |  | sets bit 0 unless bit 3 is set | documented |
| `0x0043FED0` | bullet description: set target | 64 |  | `+0x174` = id, short `+0x178`, vec4 `+0x180` | documented |
| `0x004427D0` | object update (base, dt 1/60) | 32 |  | `0x00B7D8B0` then vt+0x320 with 1/60 | documented |
| `0x00445B60` | RTTI cast to `DAT_01BE9C78` | 42 |  |  | middleware |
| `0x00445B90` | RTTI cast to `DAT_01BE9CA0` | 42 |  |  | middleware |
| `0x00445CA0` | variant: pointer if type 1 | 20 |  | returns `this + offset +0x10` when the tag byte `+0x18` is 1 | middleware |
| `0x00445CC0` | variant: pointer if type 2 | 20 |  | the same for tag 2 | middleware |
| `0x00445D40` | ray / sphere query description | 100 |  | two vec4 (start, end) and six words | documented |

### Engine helpers and small object functions (0x00445xxx..0x0051Cxxx)

| Address | Name | Bytes | Owner (vtable slot) | What it does | Status |
|---|---|---|---|---|---|
| `0x00445DB0` | bullet description defaults (2) | 112 |  | base defaults, two handles reset, `+0x140` = 0.01, `+0x12C` = −1, `+0x144` = 0xB, `+0x130..+0x138` = 0 | translated |
| `0x00448F50` | hit record copy (0x148 bytes) | 249 |  | the 0xF8 part (`0x0043E160`) plus the attacker / owner handles and tail words `+0x100..+0x144` | translated |
| `0x004AB4B0` | hit record copy (variant) | 304 |  | as `0x0043E160` with the second handle copier | translated |
| `0x004ADF40` | hit record copy (0x148, variant) | 249 |  | as `0x00448F50` with `0x004AB4B0` | translated |
| `0x00464930` | `+0xDB0` is 2 or −1 | 25 |  | the object's link state test | translated |
| `0x00467850` | object update (base, dt 1/60) | 32 |  | `0x00B7D8B0` then vt+0x320 with 1/60 | translated |
| `0x00467870` | object update (base, dt 1/60) | 32 |  | same | translated |
| `0x00467B20` | object update (base, dt 1/60) | 32 |  | same | translated |
| `0x004A1A50` | object update (base, dt 1/60) | 32 |  | same | translated |
| `0x004A1A70` | object update (base, dt 1/60) | 32 |  | same | translated |
| `0x004A1A90` | object update (base, dt 1/60) | 32 |  | same | translated |
| `0x0051BB40` | object update (dt 1/60) | 21 |  | vt+0x320 with 1/60 | translated |
| `0x00468850` | 0x18-byte record copy (with ref) | 51 |  | copies a counted reference (`0x00910AB0`) and five words | translated |
| `0x004688B0` | 0x18-byte record placement copy | 47 |  | copies six words into an existing slot | translated |
| `0x00468970` | ray-cast request init | 121 |  | two ids, start / end vec4, seven parameters | translated |
| `0x0046E870` | QTE event object: mash test A | 324 |  | base update; ends at once when Raiden's `+0x148A` bit 8 is set; otherwise after step 0, while the motion is before frame 45 and Raiden's mash count (`0x00B7C970`) is positive: the Y prompt (`0x00CBC8F0(0x4000)`), presses (`0x00B7A7C0`) subtract from `+0x940`; a full count before frame 35 succeeds: Raiden's event end (`0x00B96B30`), camera reset over 15 frames, action 0x11, vt+0x1C | translated |
| `0x0046EC90` | QTE event object: skip test B | 157 |  | ends (as above) when Raiden's `+0x148A` bit 0x10 is set | translated |
| `0x0046ED30` | QTE event object: mash test C | 324 |  | as `0x0046E870` with bits 0x18 | translated |
| `0x0047ACA0` | rigid body list init | 83 |  | two `StaticArray<RigidBodyList::ConnectMap, 256>`, link −1 | middleware |
| `0x0047F460` | entity lookup (discarded) | 23 |  | resolves an entity handle without using it | replaced |
| `0x004B6720` | entity lookup (discarded) | 23 |  | same | replaced |
| `0x004B6750` | entity lookup (discarded) | 23 |  | same | replaced |
| `0x004B5380` | entity handle → object | 37 |  | the object of a handle, or null | replaced |
| `0x0048AAF0` | ray step | 33 |  | origin += direction × t (`+0x1C`), then direction negated (sign flip of four floats) | translated |
| `0x0049B700` | RTTI cast to `DAT_01BE9C24` | 42 |  |  | middleware |
| `0x004DDCD0` | RTTI cast to `DAT_01BE9D20` | 42 |  |  | middleware |
| `0x0049CBF0` | `cXml` scalar deleting destructor | 31 | cXml[0] |  | middleware |
| `0x0049CF50` | `Ba0120` (*inferred*, beside its stop): clear its global flags | 79 |  | `+0xD74` = 0; clears `DAT_01BEA070` bits 0x100000 / 0x80000 and `DAT_01BEA094` bit 0x1000; `+0xD76` = 0 | translated |
| `0x0049CFA0` | `Ba0120`: stop | 289 |  | detaches the rider `+0xF20` (its `+0x364` bit 0x100000 cleared), the voice off, hides mesh 2, releases the camera target `+0xF44`, stops its effects (10 frames), bone 3's `+0x98` = 0, `ba0120_se_mov_motor_stop` when the motor ran, `0x00DA9610` | translated |
| `0x0049D0D0` | object: restart with gravity 1 | 41 |  | `+0x26D4` = 0, gravity scale 1 (vt+0x220), `+0x26D8` = 1 | translated |
| `0x0049D100` | object: flags | 28 |  | `+0xB94` = 1, `+0x26D4` = 0, `+0x26D8` = 1 | translated |
| `0x0049D150` | object: restart with gravity 1 (2) | 41 |  | as `0x0049D0D0` | translated |
| `0x004B4C60` | sound: set a value (3) | 40 |  | `0x00E36910(a, b)` with the sound system | middleware |
| `0x00546E40` | sound: set a value (4) | 40 |  | `0x00E36AC0(a, b)` with the sound system | middleware |
| `0x004B53D0` | attach link release | 147 |  | clears the "linked" flag (`+0xA2` bit 4) of the linked bone (or the model when −1), resets both handles, `+0x14` = −1 | translated |
| `0x004B7AC0` | 0x44-byte record copy | 115 |  | id, two handles, words | replaced |
| `0x004B7C50` | list allocation (0x70 records) | 118 |  | allocates `count × 0x70` bytes, prints the free size on failure | replaced |
| `0x004FBE50` | list allocation (4-byte records) | 120 |  | same for 4-byte records | replaced |
| `0x004BDE80` | array erase (0x50 records) | 105 |  | removes one 0x50-byte element by moving the rest down; returns the slot | replaced |
| `0x004BDF70` | link list remove by id | 108 |  | finds the link whose first word is the id, releases it (`0x004B53D0`) and erases it | translated |
| `0x004CB8D0` | `lib::Array<Entity*>` swap | 45 | lib::AllocatedArray<Entity*>[10] lib::Array<Entity*>[10] … | swaps buffer, count and capacity | middleware |
| `0x004E1300` | partner: release its hold | 91 |  | when the linked object (class `0x01BE9D20`) is not in the given state (`0x00B2EC00`), calls `0x00B2ED20` on it; clears the handle | translated |
| `0x004E1460` | partner: get | 97 |  | the linked object when it is of class `0x01BE9D20` | replaced |
| `0x004E14D0` | soldier-type request with partner (`0x1000xxxx`) | 214 |  | flags `+0x364` bit 2, `+0x18C` from `+0x135C`; in `0x1000002B` with a voice: voice 7; non-damage requests remember the previous action / `+0xDC0`; the request; clears `+0xDC0`, the motion pause, `+0xDDC`; the partner gets the same request (`0x00B39F00`); `+0xE14` = 0 | translated |
| `0x004E2700` | hit flags → reaction words | 73 |  | `+0x90` bit 0x800 clear → `+0xDC4` = 0; `+0x8C` bit 0x100000 → `+0xDC8` = 2; `+0x90` bit 0x200 → `+0xDC8` = 4 | translated |
| `0x004E3AB0` | soldier-type: partner broken off | 258 |  | the partner (not in mode 4) shaken 2 / 120, `+0x894` = 0, request `0x10000029`, its model released (`0x00A9E0D0`), `0x00B4AE90`, link released; unless invulnerable, `SetWait` and a group message (`0x0093C1F0`, 10.0 / 0.5) | translated |
| `0x004E5AA0` | soldier-type: hit reaction (partner variant) | 1032 |  | ignores non-damaging kinds; hit flag 0x40 needs the attacker check; damage (vt+0x30C); Raiden's `+0x4C0` bit 0x10: hit-stop (vt+0x21C 0.01) and gravity 2 (kinds 0x47 / 0x48 / 0x42) or 10; flags `0x20000` → `0x10000024`, `0x20` → `0x10000025`; kind 0x18D or attacker `0x20091` → `0x1000001A`; else front / back by the hit angle `+0xA9C`: `0x10000016` / `0x10000017` (`0x1000001F` / `0x10000020` with flag `0x2000000`), `0x10000021` with flag `0x800000`; at 0 hit points: death `0x1000002A` (partner released), else vt+0x198 and the hit's yaw into `+0x914` | translated |
| `0x004EC010` | `cEnemyCautionStateManager` scalar deleting destructor | 74 | cEnemyCautionStateManager[0] | destroys the ten member records | middleware |
| `0x004ECE70` | caution manager destruction (embedded at `+0xC10`) | 106 |  | as `0x004EC010` plus three more members and the base | replaced |
| `0x004EC3A0` | base vt+0x314 | 11 | ArmThrowObj[314] Ba0041[314] … | `+0x884` = 0 (ground contact off) | translated |
| `0x004EC3B0` | base vt+0x318 | 11 | ArmThrowObj[318] Ba0041[318] … | `+0x884` = 1 | translated |
| `0x004ED830` | BehaviorEmBase vt+0x244 | 13 | BehaviorEmBase[244] E3_EnemyBoard[244] … | true unless motion flag 0x21 is set | translated |
| `0x004ED860` | BehaviorEmBase vt+0x108 | 13 | BehaviorEmBase[108] E3_EnemyBoard[108] … | calls `SetWait` (vt+0x34C) | translated |
| `0x004ED890` | BehaviorEmBase vt+0x18C | 34 | BehaviorEmBase[18c] E3_EnemyBoard[18c] … | when vt+0x194 accepts: `+0xD84` = 1, true | translated |
| `0x004ED900` | BehaviorEmBase vt+0x34C default | 26 | BehaviorEmBase[34c] E3_EnemyBoard[34c] … | prints "SetWait not implemented" with the object id | translated |
| `0x004FBD50` | range test (dead) | 38 |  | compares three values, no effect | replaced |
| `0x004FBD80` | compare (dead) | 23 |  | compares two values, no effect | documented |
| `0x004FC8E0` | bone position or root | 81 |  | a bone's world position (`0x00A12290`) or the object's | translated |
| `0x004FEDE0` | object: teleport request | 76 |  | in mode 1: `+0x1048` = argument, clears the velocity / angular velocity and requests an action | translated |
| `0x0051BC70` | step > 11 hook | 15 |  | `0x00B7E5D0` after step 11 | translated |
| `0x0051C090` | set two vec4 at `+0x120` / `+0x130` | 83 |  |  | translated |

### RAY's roof body (`Em020a`): small functions

| Address | Name | Bytes | Owner (vtable slot) | What it does | Status |
|---|---|---|---|---|---|
| `0x005470E0` | Em020a vt+0x264 | 54 | Em020a[264] | hands the record's `+0x5C` to `0x00AA0920`; with the stage work's `+0x810` set the motion flag `0x1000000` | documented |
| `0x00547120` | Em020a vt+0x54 | 79 | Em020a[54] | moves the four path points `+0x1D50`/`+0x1D58`/`+0x1D60`/`+0x1D68` by the change of x / z since `+0x1E00` / `+0x1E08`, base | documented |
| `0x00547350` | Em020a vt+0x158 | 41 | Em020a[158] | true for hit kinds 0x12 / 0x13 / 0x14 when not hit-stopped | documented |
| `0x00547760` | Em020a action: settle | 125 |  | unit `0x51` (flags `0x8100000`), clears `+0x1634`, `+0x6EC`, `+0x20E0`; then action 0 and `+0x20E8` = y | documented |
| `0x00547800` | Em020a action: stop the stream | 223 |  | unit `0x35` (10 frames), clears `+0x6EC` / `+0x20E0`, `+0x1634` = 1, ends the bullet `+0x15F0`, effect slot `+0x1640` at 10; root motion off; at its end `SetWait` | documented |
| `0x00547930` | `NEWTOWER` point (root) | 95 |  | transforms a local offset by the placed object `NEWTOWER` (`0xF0015`)'s matrix | documented |
| `0x00547990` | `NEWTOWER` point (bone 1) | 104 |  | the same on its bone 1 | documented |
| `0x00547BD0` | Em020a: pod targets | 219 |  | four times: when the pod's target resolves, `0x00B74960(+0xA88)` (the distance check) | documented |
| `0x00547F50` | Em020a vt+0x208: look / lock point | 993 | Em020a[208] | bone 6 minus 2 m (at least 21.5); actions 6 / 7 / 0xC: bone 6 + 1 m; action 8 with flag 10 or action 9 before step 2: 6 m along bone 0x13, ≥ 21.5, raised to Raiden's z + 5; in mode 2: bone 6 + 5 m (action 0x14: +1 in step 0x39, else −5) plus 30 m ahead (10 m when Raiden is below y + 70; 0 in action 0x14 with `+0x940`) | documented |

### RAY's roof body (`Em020a`): the tower, the head pool, the stream (0x00548xxx..0x00558xxx)
Actions as `docs/re/functions.md` "RAY on the roof" lists them (`0x00559860` dispatch). `NEWTOWER` is the tower object placed as `0xF0015` (body) / `0xF0018` (its camera / collision part). The head pool is three 0xE0-byte slots at `+0x2290` (state byte `+0x2291`, flags `+0x2290` bit 0 armed / bit 1 hit, bone `+0x2294` = `0xE00` / `0xE10` / `0xE11`).

| Address | Name | Bytes | Owner (vtable slot) | What it does | Status |
|---|---|---|---|---|---|
| `0x005483F0` | Em020a: start stream 2 | 45 |  | `+0x2268` = 2 (stream mode), timers `+0x226C` / `+0x2270` / `+0x2274` cleared, `+0x2278` = 3 | documented |
| `0x00548420` | Em020a: tower climb camera / sound | 210 |  | while `+0x227C`: with `NEWTOWER` (`0xF0018`) and Raiden: Raiden's height above 120 m drives a value eased 0.1 a frame toward 181 − 1.2 × (y − 120) (`+0x2280`), sent per 1/60 s to the sound system (`0x00E36910(0, v)`); stops below 120 m | documented |
| `0x00548500` | Em020a: head pool reset | 74 |  | clears the three slots (flags, state, timers) and stops their effects (10 frames) | documented |
| `0x00548550` | Em020a: any head pool slot armed and hit | 41 |  | true when one slot has bits 0 and 1 | documented |
| `0x005486C0` | Em020a: effect timer `+0x2100` | 150 |  | while set: `+0x2108` counts down, then `+0x2104`; at 0 the effect slot `+0xDD0` ends (10 frames), both timers −1, `+0xDCC` = 0 | documented |
| `0x0054A690` | Em020a think 0x10..0x13: the tower climb | 574 |  | once Raiden is below 178 m: the tower (`0xF0018`) plays `DAT_0163B604` (non-looping), its `+0x364` bit 2 and two collision flags cleared, the climb camera on, the tower nudged (x + 0.5, z + 3.5); with motion flag 10 the `gareki` (rubble) meshes of `NEWTOWER` are shown; below 151 m action 0x12, below 90 m action 0x14 and the stream stopped | documented |
| `0x0054A8E0` | Em020a action 0x10 | 174 |  | placed 20.22 m along `NEWTOWER`'s z; unit `0x3F` (32 frames); clears `+0x924`, `+0x940`, `+0x6EC` | documented |
| `0x0054A9A0` | Em020a action 0x11 | 277 |  | placed on the tower as 0x10; unit 8 (8 frames, non-looping), a 60-frame wait (`+0x924` = 10), then `SetWait`, yaw −45°, `+0xE84` = 240 | documented |
| `0x0054ADC0` | Em020a: head pool bones | 84 |  | resets the three slots' handles and sets their bones `0xE00` / `0xE10` / `0xE11` | documented |
| `0x0054AE90` | Em020a: head pool slot state 0 | 113 |  | first frame: clears its bone's link flag, stops its effect (5 frames), clears the flags | documented |
| `0x0054AF10` | Em020a: head pool slot state 2 (hit) | 111 |  | sets bit 1 for 15 frames (by RAY's time scale), then clears it and returns to state 1 | documented |
| `0x0054B090` | Em020a action 0xC: the head hit | 893 |  | head pool update (`0x0054AF90`); unit `0x31` (32 frames), the stream / bullet `+0x15F0` ended, effect slot at 10; eases x to `DAT_01881420` and z to 119.5 (rate RAY's time × 0.5); unit `0x32`, then a hold of 420 frames (300 on Normal, 180 above), unit `0x33` easing z to `DAT_01881428`; at the end z = 116.5 and `SetWait` | documented |
| `0x0054C680` | Em020a action 0x15 | 413 |  | unit `0x47` (8 frames); at frame 227 an effect slot (60) and a hit object (attack 100 / 0x1E / 0x96 / 0xA00, kind 0x14, `0x00AD09E0` type 6) on its model; at 460 it is removed; `SetWait` at the end | documented |
| `0x0054C820` | Em020a vt+0x19C: hit relay | 238 | Em020a[19c] | as Sam's (`0x004202B0`) unless the hit's flag `0x10000000`; flag `0x20000000` (not a counter) plays `core_se_impact_kick` at the hit point | documented |
| `0x0054C910` | Em020a: arm a head pool slot | 148 |  | the first free slot: its bone linked (flag 4) and placed at the point, armed, state 1, speed argument in `+0x14` | documented |
| `0x005502E0` | Em020a action 3 (not in the cycle) | 1728 |  | unit `0x2A`, x eased 0.4 a frame toward 310; every 15 then 30 frames a shoulder missile (`0x3B002`, kind 0x16, bullet 100 / 0x1E / 0x96 / 0xA00) from the six pods `0x806`..`0x80B` in turn toward Raiden ± 5 m (speed 1.0, range 800); unit `0x2B`: a big hit object (kind 0x35, 300 / 300) for 300 frames and an event camera (`0x00E015D0`: 0xA00, mode 2, point (x, 22, 106.5)); Raiden's invulnerability noted (`+0x940`); unit `0x2C` → `SetWait`, `+0xE84` = 3..4 s | documented |
| `0x005511C0` | Em020a actions 0x12 / 0x13: on the tower | 1033 |  | placed on the tower; units `0x41` (2.5× / 1× for 0x13) → `0x43` with an event camera (mode 4) → `0x44` (`0x4C` for 0x13) with a hit object (kind 0x56, parameter 0x1D's damage / level / power) and stream 2 started → `0x45` → `SetWait` | documented |
| `0x005515F0` | Em020a action 0x14: off the tower | 784 |  | unit `0x47` (1.1×), yaw step 4.5°, placed on the tower; frame 190: event camera (mode 4); 227: the hit object (parameter 0x1D); from 170: eased toward the tower point at z 15.02; 460: hit object removed; `SetWait` | documented |
| `0x00551900` | Em020a: posture layer and the `+0x1630` meshes | 510 |  | layer state `+0xE90`: plays unit `0x58` on layer 2 (16 frames, 0.7 weight) while `+0xE88` or motion flag 0x35 asks, fades it (`0x00A94BC0`) after; with `+0x1634` clear: an event camera (mode 2) and the meshes named `DAT_0164152C` hidden; when `+0x1634` returns, effects off and the meshes shown again | documented |
| `0x00551B80` | Em020a vt+0x358: event camera call | 101 | Em020a[358] | the model-bound helper on Raiden's id, the camera owner his model, an optional target, `0x00A8C8B0(0x20200)` | documented |
| `0x00551BF0` | Em020a: event camera at a point | 135 |  | as `0x00551B80` with a point handed to `0x00E00B40(0x20200)` | documented |
| `0x00552BE0` | Em020a: stream 2 (along `NEWTOWER`) | 7600 |  | every 15 frames (`+0x226C`) a shoulder missile from pods `0x800`..`0x805` in turn (`+0x2270`): bullet kind 9, `0x3B002`, BulletId `0x57`, parameter 0x1C (damage, level, power), aimed by a five-point path through `NEWTOWER`'s bone 1 frame (per pod: (±3 / 0, 0, 8..10) ahead of the pod, then points at heights 44, 63..74, 72..90, 183 with small x / z offsets, z offsets 4.2 / 0.8 by difficulty for pods 2 and 5), the path fitted by `0x00ADD9D0` (pod 5's only above Normal); on higher difficulties a second timer `+0x2274` adds missiles | documented |
| `0x005549F0` | Em020a: head pool slot state 1 (flying) | 834 |  | first frame: links its bone, an effect helper (0xCD) on it; then moves the bone toward Raiden + 1.3 m at the slot's speed × RAY's time; on arrival state 2 | documented |
| `0x00554D40` | Em020a action 0x19: head down | 1317 |  | flags (`+0x1D70`, `+0x1600..+0x1604`, `+0xE88`, `+0x8C8`); layers 3 / 2 / 5 faded; unit `0x37`; in mode 0x12: the `Em020A Head` object (`0x2020C`) created, `head_down` meshes hidden, `in_head_down` shown; the effect slot `+0xDD0` ends; `0x14` requests the arm's action 5; x eased to 309.5; once `+0x2260` is set: event cameras (`0x111` for 0x13, `0x110` for 0x14) on Raiden | documented |
| `0x00557E00` | Em020a: foot-down effects | 1088 |  | bones `0xE10` / `0xE11` (feet) and `0x2B` / `0x20`: when a foot's height crosses 0.01 → 0.09 (with hysteresis `+0xE92` / `+0xE93`), a ground effect at bone `0x2B` / `0x20` projected down with the ray `em0200_ray` and the camera call (`0x20200`); stores the old position in `+0x1E00` | documented |
| `0x00558280` | remove every object of an id | 122 |  | collects the entities of the id (`0x00A7F440`, up to 256) and removes each (`0x009FDDE0`) | documented |
| `0x00558300` | Em020a think 0x19 | 1084 |  | with the head object (`0x2020C`) resolved: waits for Raiden's `+0x3E18` / `+0x3E1C`; in mode 0x12 an event camera at bone 6 and the meshes `DAT_01641424` hidden (global `DAT_01B77CD4` bit 4 set); modes 0x13 / 0x14 / 0x19 / 0x17 hide `wp_ar` / `wp_al` / `wp_rr` / `wp_rl` (bit 0x40 set for 0x14); damage `+0x20D8` / `+0x20DC` (vt+0x30C), hit points kept ≥ 1; on loss: the head object removed, `head_down` shown, `in_head_down` hidden; action 0xD, `+0xE84` = 3..4 s | documented |
| `0x00558760` | Em020a vt+0x50: per-frame post | 1311 | Em020a[50] | `+0x20FC` = 0, base, foot effects; up to five shockwave colliders (`+0x2010..+0x2020`) built at bones 0x114 / 9 / 0x36 / 0x3B (matrices from the bone, height Raiden's, ≥ RAY − 5 m) through `0x00920C60` | documented |
| `0x00558D10` | Em020a: head pool update | 68 |  | runs each slot by state (0 / 1 / 2) | documented |

### Other objects in 0x0057xxxx..0x005Cxxxx

| Address | Name | Bytes | Owner (vtable slot) | What it does | Status |
|---|---|---|---|---|---|
| `0x0057E970` | action is 0x13D | 16 |  | true when `+0x618` = 0x13D | documented |
| `0x005912B0` | an object's hit intake (class `0x01B34EB0` / `0x01B35140`) | 671 |  | picks the highest-priority damaging hit of the frame (kind ≠ 0x147); kind 0x143 sends the attacker message 0x6C (step 3); else damage of `+0x1980` (0x140 by default), the game work's +0x2C, step 8 / 9 (random) or 0xB at 0 hit points, vt+0x198 and message 0x6D to the attacker | documented |
| `0x005AD690` | entity getter `+0x12E4` | 36 |  | of the resolved object | documented |
| `0x005AD6C0` | entity getter `+0x12E8` | 36 |  | of the resolved object | documented |
| `0x005CA1A0` | `Et0006` (Raiden's Blade Mode effect object): set mode | 67 |  | unless 2 or unchanged: effects stopped, `+0x8D8` = mode, action 1 | documented |
| `0x005CA1F0` | `Et0006`: set vec4 `+0x8E0` | 42 |  |  | documented |
| `0x005CA220` | `Et0006`: set vec4 `+0x8F0` | 42 |  |  | documented |
| `0x005CA2A0` | `Et0006`: set frame | 107 |  | matrix `+0x870` and two vec4 `+0x8B0` / `+0x8C0` | documented |
| `0x005CA330` | `Et0006`: its effects' size scale | 32 |  | `+0x95C` = `+0x960` = `+0x964` = value, flag `+0x968` bit 0x10: the effect controller `+0x900`'s scale, multiplied into each object's size by `0x00EFB5E0` / `0x00EFBD40` (see `functions.md` `0x00BB4C70` section) | documented |
| `0x005CBB20` | event object: action by name | 964 |  | stores a 4-character code (`+0x898..+0x89B`) and requests the action whose name matches (a table of names → actions 4, 9, 5, 6, 0x10, 0x12, 0x13, 0x14, …) | documented |

### Em0010 (soldiers): vtable slots, actions and helpers (0x00B29xxx..0x00B2Exxx)
Action ids are `Em0010`'s (`exec` = `Em0010_updateMain` `0x00B5F290`, `think` = `0x00B5D0A0`). Families: `0x5xxxx` the mode-2 actions (`SetWait` with `+0x1744` = 2; "HAIZURI" crawling waits), `0x6xxxx` the legless mode (`+0x1744` = 1), `0x7xxxx` scripted / event poses, `0x1000xxxx` a partnered variant (actions of the soldier class's derived bodies; "KamaeWaitSlider" stance), `0x11xxxx` the guard stance, `0x12xxxx` the shield. Units are animation-map ids of `Em0010_animationMap.bxm`.

| Address | Name | Bytes | Owner (vtable slot) | What it does | Status |
|---|---|---|---|---|---|
| `0x00B29220` | Em0010 vt+0xFC: pause | 30 | Em0010[fc] | base pause, `+0x1AB4` = −1, `+0xDD4` bit 0x1000000 | documented |
| `0x00B29240` | Em0010 vt+0x100: resume | 59 | Em0010[100] | base resume, clears bit 0x1000000; its voice object gets message 0x1F | documented |
| `0x00B29280` | Em0010 vt+0x104: pre-draw | 66 | Em0010[104] | base; when the camera manager (`0x00E678D0(2)`) has a view, vt+0x31C; `+0x168C` = 1 | documented |
| `0x00B292D0` | Em0010 vt+0x10C | 35 | Em0010[10c] | for weapon objects `0x30030` / `0x30070` returns the weapon handle, else 0 | documented |
| `0x00B29370` | Em0010 exec 0x100003: walk start | 176 |  | `+0xDD4` bit 0x800000; unit `+0x197E` (18 frames); turns to the target (1.0, 0.1°, 5°) | documented |
| `0x00B29670` | Em0010 exec 8 | 290 |  | `+0x168C` = 1; unit `0x44F` → turning toward `+0x1ABC` (1.0, 2°, 10°) → unit `0x450` → loops | documented |
| `0x00B29880` | Em0010 think 5 | 20 |  | in action 0: `+0x13A0` = 1 | documented |
| `0x00B298A0` | Em0010 exec 5: idle variations | 440 |  | `+0x13A0` = 1; one of units 0x23..0x26 (0x85..0x88 for weapon mode 2; `0x465` with `+0xDDC` 0x8000) then 5 (`0x2E5` / `0x454`), looping | documented |
| `0x00B29D40` | Em0010 exec 0x110000: guard hold | 193 |  | a 60..90-frame wait (`+0x920`), `+0x924` = 3 counting down, then `SetWait` | documented |
| `0x00B29E20` | Em0010 exec 0x110001: guard stance | 347 |  | unit `+0x199A` (10 frames, non-looping); 60..90 frames; unit `0x481` with `+0xDD8` 0x2000 stops the world slow sound (`0x00E36B50`); effects stopped; then `SetWait` | partial |
| `0x00B2A090` | Em0010 exec 0xF: battle wait | 380 |  | one of three units (`+0x197E`, `+0x1980`, `+0x1982`) at 0.8..1.2 speed, held 3..6 s (`+0x920`), `+0x1740` = 0, then `SetWait`; turning to the target (0.1, 0.1°, 5°) | documented |
| `0x00B2A4E0` | Em0010 think 0x25 | 23 |  | without `+0xDD8` 0x2000000 → `SetWait` | documented |
| `0x00B2A510` | Em0010: every-Nth counter | 138 |  | first call arms N = parameter 0x5D + rand(parameter 0x5E) (`+0x1AD0`), counts calls (`+0x1AD4`) and returns false on the Nth (then clears `+0xDD4` 0x2000); `+0xDD4` 0x1000 blocks it | documented |
| `0x00B2A660` | Em0010: release the held object | 222 |  | detaches its handle (`0x00A9E0D0`); if it accepts (vt+0xD8(1)) throws it with (0, 10, 0) and a 5..10° / 10..20° spin | documented |
| `0x00B2A740` | Em0010 vt+0x2C | 63 | Em0010[2c] | stops two effect sets (9 frames each) | documented |
| `0x00B2A800` | Em0010 vt+0x110: set visible | 438 | Em0010[110] | base, then each of its ten attachments' vt+0x110; `+0xDD4` bit 0x40000 = hidden | documented |
| `0x00B2A9C0` | Em0010 vt+0x1C: show | 206 | Em0010[1c] | base show, then its three weapons' vt+0x1C | documented |
| `0x00B2AA90` | Em0010 vt+0x20: hide | 206 | Em0010[20] | base hide, then its three weapons' vt+0x20 | documented |
| `0x00B2B350` | place on a partner by the motion | 129 |  | yaw = partner yaw + the motion's root yaw, position = partner + rotated motion offset | documented |
| `0x00B2B450` | release `+0x654` handle | 50 |  | clears the link and the handle | documented |
| `0x00B2B4A0` | Em0010 exec 0xA0021 | 323 |  | unit `0x2FD` (16 frames), arms the shared attack cooldown (2.5), motion pause; at its end `SetWait` and `+0xFBC` = 600..900 frames; turns on flags 0 (8°) / 10 (2°) | documented |
| `0x00B2B5F0` | weapon pick-up check | 166 |  | base update (dt 1/60); unless busy (`0x00C070A0`), with motion flags 0x1C / 0x11 Raiden's pick-up test (`0x00B94500`) and the item take (`0x00C07980`) end the event (`0x00B96B30`) | documented |
| `0x00B2B880` | object: play the falling motion | 63 |  | `DAT_0163B604` (non-looping), action 1 | translated |
| `0x00B2B8C0` | object: play `DAT_0163BBB8`, action 2 | 63 |  |  | translated |
| `0x00B2B900` | object: play `DAT_0163BBB8`, action 1 | 63 |  |  | translated |
| `0x00B2B970` | magazine: drop step | 100 |  | on motion flag 0x30 the physics on (`+0xA64` = 1); at the end step 2, `+0xA60` = 10 | documented |
| `0x00B2B9E0` | object: event step | 82 |  | first frame vt+0x20 and its camera target released; motion flag 0x31 → vt+0x1C | documented |
| `0x00B2BA90` | Raiden: leave the event | 56 |  | Raiden's `0x00BA6810(1, 1)` then vt+0x388 | documented |
| `0x00B2BB20` | Em0010 vt+0x2AC | 15 | Em0010[2ac] | `+0xDD4`: clears bit 0x40, sets bit 0x20 | documented |
| `0x00B2BCA0` | object: play a named motion as action 0 | 80 |  | `+0x8C0` = argument, `+0x8C4` = 1 | translated |

### cEm0010Magazine and the soldier's weapons

| Address | Name | Bytes | Owner (vtable slot) | What it does | Status |
|---|---|---|---|---|---|
| `0x00B2B6A0` | cEm0010Magazine vt+0x40: startup | 204 | cEm0010Magazine[40] | base; motion `DAT_0163B5F4`, collision group 2, action 0; its voice set-up (flags 0x100, 0x80, 8, 1, 2, 0x20) | documented |
| `0x00B2B780` | cEm0010Magazine vt+0x50 | 16 | cEm0010Magazine[50] | base post-update and motion update | documented |
| `0x00B2B790` | cEm0010Magazine vt+0x54: follow the gun | 228 | cEm0010Magazine[54] | while held: copies the gun's bone 3 frame (matrix, position, rotation, scale) | documented |
| `0x00B2DD90` | Em0010WeaponShield vt+0x50 | 52 | Em0010WeaponShield[50] | base; its voice / effect follows (`0x008F3CB0`) unless dropped | documented |
| `0x00B2DDD0` | Em0010WeaponShield vt+0x54 | 103 | Em0010WeaponShield[54] | base; when dropped, the voice tracking (`0x008F7700`); a dropped shield touching the ground on a cut layer is removed | documented |
| `0x00B2DE70` | weapon: drop | 82 |  | vt+0xD8(0), the falling motion, action 0, `+0x8C4` = 1 | documented |
| `0x00B2DED0` | weapon: pick up | 98 |  | vt+0xD8(1); voice vt+0xC8 at the front point (`0x00A925A0`), bone 0 `+0x40` | translated |
| `0x00B2DF80` | Em0010WeaponShield vt+0xD8: held flag | 85 | Em0010WeaponShield[d8] | `+0x8D4` = argument, its voice told (on / off) | documented |
| `0x00B2DFE0` | Em0010RPGBullet vt+0x40: startup | 93 | Em0010RPGBullet[40] | base (`0x00A91E90`), the idle motion, collision group 2, action 0 | documented |
| `0x00B2E050` | object action 0: idle | 87 |  | first frame plays `DAT_0163B5F4` and releases its camera target | documented |
| `0x00B2E0B0` | object action: fall | 147 |  | plays `DAT_0163B604`; motion flag 10 → vt+0x1C; at the end action 0 | documented |
| `0x00B2E160` | Em0010: end on a group event | 42 |  | when `0x00A82E80` and `+0x18F0` → `SetWait` | documented |
| `0x00B2E190` | Em0010: end on a group event (2) | 42 |  | same | documented |

### Em0010: legless / mode-2 / partnered actions

| Address | Name | Bytes | Owner (vtable slot) | What it does | Status |
|---|---|---|---|---|---|
| `0x00B2BCF0` | Em0010 exec 0x60001: legless crawl start | 210 |  | unit `0x367` (`0x491` for leg kinds 8 / 9, mirrored for 8), `+0x13A0` = 1; turns (0.1, 1°) | documented |
| `0x00B2BDE0` | Em0010 exec 0x60002 | 259 |  | unit `0x368` (`0x499` / `0x493` for kinds 8 / 9), pause; at the end `SetWait`, `+0x1088` = 30 | documented |
| `0x00B2BF00` | Em0010 exec 0x60004 | 140 |  | unit `0x36B` (`0x49B` / `0x495`) | documented |
| `0x00B2BFA0` | Em0010 exec 0x60005 | 167 |  | unit `0x36D` (`0x49C` / `0x496`) → `SetWait` | documented |
| `0x00B2C070` | Em0010 exec 0x60009 / 0x6000A: legless turns | 258 |  | unit `0x374` / `0x375` (kinds 8 / 9: `0x4A4` / `0x4A3`, mirrored), turning (0.2) | documented |
| `0x00B2C180` | Em0010: legless wait layer | 102 |  | layer 2 cleared; unit `0x36C` (`0x49D` / `0x497`) on layer 2, looping | documented |
| `0x00B2C280` | Em0010 exec 0x50002 | 220 |  | unit `0x37F` (`0x388` with `+0x1748` bit 1), pause; `SetWait`, `+0x1088` = 30; turning | documented |
| `0x00B2C370` | Em0010 exec 0x50004: crawl wait | 224 |  | the 1-D blend node "HAIZURI ASS WAIT" over units `0x386` / `0x382` / `0x385` (−1 / 0 / +1, mirrored with `+0x1748` bit 1), parameter = the aim `+0x1590` | documented |
| `0x00B2C460` | Em0010 exec 0x50005 | 136 |  | unit 900 (mirrored by `+0x1748`) → `SetWait` | documented |
| `0x00B2C4F0` | Em0010: mode-2 wait layer | 79 |  | unit 899 on layer 2, looping, mirrored by `+0x1748` | documented |
| `0x00B2C550` | Em0010 exec 0x50007 | 145 |  | unit `0x389` (mirrored by `+0x1748`) → `SetWait` | documented |
| `0x00B2C600` | Em0010 exec 0x1001A | 145 |  | unit `0x53C` (mirrored by `+0x1748`) → `SetWait` | documented |
| `0x00B2C6B0` | Em0010 exec 0x10000000 | 96 |  | unit `0x3A5` | documented |
| `0x00B2C720` | Em0010 exec 0x10000001 | 99 |  | unit `0x3A8` | documented |
| `0x00B2C790` | Em0010 exec 0x10000002: stance wait | 226 |  | the blend node "KamaeWaitSlider" over units `0x3AC` / `0x3A9` / `0x3AD` (+1 / 0 / −1), parameter `+0x1590`; `+0xFA4` = 0 | documented |
| `0x00B2C890` | Em0010 exec 0x10000003 | 99 |  | unit `0x3AA` | documented |
| `0x00B2C940` | Em0010: aim toward the partner's target | 124 |  | `+0x1590` eased 0.1 toward the target's pitch × 4/π clamped ±1 (as the gun aim) | documented |
| `0x00B2C9E0` | Em0010: aim (copy) | 124 |  | same | documented |
| `0x00B2CAB0` | Em0010 exec 0x10000016..0x10000019 | 117 |  | unit `0x41E` (`0x41F` for 0x10000017) | documented |
| `0x00B2CB40` | Em0010 exec 0x1000001B..0x1000001E | 117 |  | unit `0x426` (`0x427` for 0x10000017) | documented |
| `0x00B2CCA0` | Em0010 exec 0x1000001A | 138 |  | invincible 10 frames (vt+0x220 `+0x8D8`); unit `0x423` or `0x424` at random | documented |
| `0x00B2CD40` | Em0010 exec 0x1000002B | 170 |  | unit `0x3F2` (`+0xFA4` = 1), then `0x3F3` | documented |
| `0x00B2CE10` | Em0010 exec 0x1000002C | 109 |  | a frame later unit `0x3C0` (`0x00AA4120`) | documented |
| `0x00B2CED0` | Em0010 exec 0x10000025 | 109 |  | a frame later unit `0x438` | documented |
| `0x00B2CF50` | Em0010 exec 0x1000001F | 99 |  | unit `0x430` | documented |
| `0x00B2CFD0` | Em0010 exec 0x10000020 | 99 |  | unit `0x431` | documented |
| `0x00B2D040` | Em0010 exec 0x10000021 | 304 |  | units `0x433` → `0x434` → `0x435` | documented |
| `0x00B2D1A0` | Em0010 exec 0x1000000E | 99 |  | unit `0x418` | documented |
| `0x00B2D210` | Em0010: clear `+0x19D4` | 40 |  | and stop its effects (10 frames) | documented |
| `0x00B2D2E0` | Em0010 exec 0x10015: shield bash chain | 952 |  | units `0x2A8` / `0x2A9` alternating with `0x2B6` / `0x2B7`: each hit (`+0xDD4` bit 0x10000) counts `+0x940`; at the count `+0x1AC4` → `0x2B8` → `SetWait`; flag 0xF with `+0xDD4` 0x8000 or the motion end branches to `0x2B2` / `0x2B1` → `SetWait`; turning on flag 0 (0.2, 0.1°, 10°) | documented |
| `0x00B2D6E0` | Em0010 exec 0x10014 | 227 |  | `+0xDB4` bit 2; unit `0x2B4` → `SetWait`; turning on flag 0 | documented |
| `0x00B2D970` | Em0010 exec 0x1000D | 159 |  | `+0xDB4` bit 2; unit `0x280` → `SetWait`; facing the target | documented |
| `0x00B2DA20` | Em0010 exec 0x1000E | 159 |  | unit `0x281`, as `0x1000D` | documented |
| `0x00B2DAD0` | Em0010 exec 0x1000F | 159 |  | unit `0x282`, as `0x1000D` | documented |
| `0x00B2DB90` | Em0010 exec 0x70000 | 92 |  | unit `0x454` | documented |
| `0x00B2DC20` | Em0010 exec 0x70009 | 169 |  | unit `0x489` or `0x48A` at random → `SetWait` | documented |
| `0x00B2DD00` | Em0010 exec 0x7000D | 133 |  | unit `0x487`, `+0x4A0` = 0 → `SetWait` | documented |

### Em0010 (soldiers): helpers, weapons and actions (0x00B2E1C0..0x00B34C00)

| Address | Name | Bytes | Owner (vtable slot) | What it does | Status |
|---|---|---|---|---|---|
| `0x00B2E1C0` | Em0010: wait for the group event | 61 |  | first frame `+0x13A0` = 1; then `SetWait` once `0x00A82E80` and `+0x18F0` | documented |
| `0x00B2E200` | Em0010: set the next-attack timer | 45 |  | `+0x1088` = seconds × 60 (+120 frames with `+0x4A8` bit 0x40) | documented |
| `0x00B2E2D0` | Em0010: swap the weapon slots | 368 |  | swaps `+0x13DC` / `+0x13E0` (weapon kinds) and their attachments (kind 6 re-links both); effects stopped; kind 2 (rifle): magazine count = battle parameter 0x9B (0x9C when `0x00AC8470`); kind 3: `+0x12D0` = `+0x12D4` = 1; `+0x19D0` = parameter 0x71 × 60 | documented |
| `0x00B2E550` | Em0010: drop both held weapons' links | 153 |  | vt+0x25C(−1, 0, 0) on the two weapon objects | documented |
| `0x00B2E5F0` | Em0010: unit set by weapon style | 549 |  | fills the unit table `+0x197C..+0x19A4` (waits, walk, run, turns, steps …) for style 0 (blade `0x241`..), 1 (`0x454`..), 2 (rifle `0x292`..), 3 (`0x521`..), 4 (RPG `0x268`..) | documented |
| `0x00B2E880` | Em0010: busy flags | 46 |  | true with `+0xDD4` bits 0x800 / 0x400 / 0x200 or `+0xDD8` bit 0x200000 | documented |
| `0x00B2E8F0` | Em0010 vt+0x348 | 33 | Em0010[348] | false with `+0xDD4` bit 0x100, else the base test (`0x00AC87B0`) | documented |
| `0x00B2E920` | Em0010: aim point (head) | 132 |  | with the soldier's area link valid: when Raiden's state allows (`0x00A8D3D0(7)`) and the soldier is below `+0x8E4`, the aim point `+0x1A40` = Raiden's `+0x16D0` + 1 m up | documented |
| `0x00B2E9B0` | Em0010: aim point (feet / body) | 179 |  | unless a path / obstacle probe is pending: `+0x1A40` = the floor probe hit `+0x1930`, or Raiden's `+0x16D0` when `0x00A8D3D0(8)` | documented |
| `0x00B2EA70` | Em0010: aim point (state 10) | 98 |  | `+0x1A40` = Raiden's `+0x16D0` when `0x00A8D3D0(10)` | documented |
| `0x00B2EB10` | Em0010: weapon kind is 1 / 5 / 6 / 7 | 38 |  |  | documented |
| `0x00B2EB60` | Em0010: distance to the target | 67 |  | the planar or the full distance (`0x00AC81F0` / `0x00AC8270`) by `+0xDD8` bit 0x2000000 | documented |
| `0x00B2ED20` | Em0010: reset its caution table | 18 |  | copies the 0x90-byte defaults `DAT_018A7C18` into `+0xD80`, squares the yaw limits (`0x00A82B40(.., 4)`), restores the level | documented |
| `0x00B2EDB0` | Em0010 vt+0x2FC | 12 | Em0010[2fc] | `+0x19B8` ≠ 0 | documented |
| `0x00B2EDC0` | Em0010: set alpha | 518 |  | clamps to 0..1, its own alpha (`0x00AC8FD0`) and every mesh's `+0x1C` of the body parts 0 / 2 / 3 / 4 and the attachments | documented |
| `0x00B2EFD0` | Em0010: voice timer | 56 |  | `+0x1B4C` = (5 + 0.1 × rand(1..10)) s in frames | documented |
| `0x00B2F010` | Em0010: start vanishing | 74 |  | `+0x1B24` = 1, effects off, alpha mode, visible, `+0xF40` = 150 frames, effect `0x1CC` | documented |
| `0x00B2F060` | Em0010: voice "vs type" | 132 |  | posts `em0010_vs_type_a`..`_e` by the argument | documented |
| `0x00B2F0F0` | Em0010: failed-action voice lines | 274 |  | steps `+0x1B54`: `vs_type_e`, 60 frames, `em0010_vo_line_action_fail`, wait for its end, 30 frames, `em0010_vo_line_tandem_lost`, then the type voice of `+0x1B50` | documented |
| `0x00B2F250` | CardboardSlashSlot vt+0x14: release | 13 | CardboardSlashSlot[14] | calls the object's destructor (vt+0) with 1 | documented |
| `0x00B2F270` | Em0010 react-think 0xC0004 | 284 |  | step 2: `+0x19C0` = 1, its hit body off (`+0x364` bit 0x400000), unit `0x397`, the group (`0x00C209F0`) vt+0x14(10); else unit `0x396` (non-looping) and waits for its end | documented |
| `0x00B2F430` | Em0010: carry the weapons along | 488 |  | detaches (`0x00ACED80`) and copies its position / rotation into its three attachments | documented |
| `0x00B2F6A0` | Em0010 think 0xA0004 / 0xA0006 / 0xA0008 / 0xA0013 / 0xA0019 | 22 |  | `+0x1764` clear → vt+0x1F0(0) | documented |
| `0x00B2F6C0` | Em0010 think 0xA0006 | 22 |  | same | documented |
| `0x00B2F6E0` | Em0010 think 0xA0008 | 22 |  | same | documented |
| `0x00B2F770` | Em0010 think 0xA0013 / 0xA0019 | 22 |  | same | documented |
| `0x00B2F940` | Em0010 exec 0xB000A: fade out and vanish | 211 |  | invincible 10 frames (vt+0x220 `+0x8D8`); first frame alpha mode, visible, `+0xDD4` bit 0x40000 cleared, 150 frames, effect `0x1CC`; alpha falls 0.01 × dt a frame; removed (`0x009FDDE0`) when the 150 frames are up | documented |
| `0x00B2FA30` | Em0010 exec 0xB000B | 87 |  | `+0xDD8` bit 0x800000, alpha mode, its area link message 5, `0x00A937E0` | documented |
| `0x00B2FBF0` | RTTI test `DAT_01BE9D28` | 42 |  | the object when it is of that class | documented |
| `0x00B2FC20` | RTTI test `DAT_01BE9D2C` (`Em0010Shield`) | 42 |  |  | documented |
| `0x00B2FD20` | Em0010 vt+0x30: death clean-up | 228 | Em0010[30] | base; `+0xDD8` bit 0x4000000; two hold records reset (−1); with `+0xDDC` 0x2000 its partner broken off (`0x004E3AB0`); effects stopped (9 frames ×2); `0x00A87B80` | documented |
| `0x00B2FE10` | Em0010 vt+0x14C: can take a hit kind | 150 | Em0010[14c] | alive, not dying, not invulnerable, `+0x1744` ≠ 1: 0x24 when not busy and `+0x19B8` clear; 0x28 / 0x29 / 0x26 / 0x27 always; 0x25 with `+0x19B8` clear | documented |
| `0x00B2FEC0` | Em0010 exec 0x100005: follow a path | 445 |  | invincible 5 frames (vt+0x220 `+0x8D8`); first frame finds path `+0xB24` (`0x00D46690`; none → `SetWait` with a message), unit `+0x198A` (8 frames); then walks it at 0.15 × dt, yaw along it, `SetWait` at its end | documented |
| `0x00B30080` | Em0010 exec 0xC: fall back | 654 |  | units `0x1FE` → `0x1FF` (×10 loops) → `0x200` → `SetWait`; 600-frame budget; within (4 + √`DAT_01646208`) m it nudges the yaw by ±20°; turning (0.1, 0.01°, 5°) | documented |
| `0x00B30330` | Em0010 think 0xD | 119 |  | with a target: in step 3 stops (step 4) when Raiden is behind (> 135°), or at 9 m | documented |
| `0x00B303B0` | Em0010 exec 0x15: climb / vault | 634 |  | units `0x4FE` → `0x4FF` (rising 0.1 a frame toward a ray hit 1 m ahead of bone `0xF00`, x / z eased 0.1 to `+0x16D0`) → `0x500` → `SetWait`; flag 12 → vt+0x318 | documented |
| `0x00B30650` | Em0010 exec 0x10005 / 0x10006: dodge step | 643 |  | unit `0x1F1` (`+0xDB4` bit 2), turns, the next-attack timer from `+0x18E4`, invincible 15 frames (vt+0x220 `+0x8D8`), an offset (−1.5, 0, 0.8) rotated; at its end `SetWait` and `+0x1088` = `+0x18E4` × 60 (+120); flag 10 eases toward the target + offset; flag 0 turns and arms Raiden's 15-frame slow cue (`0x00B7AB80`) once | documented |
| `0x00B309C0` | Em0010 vt+0x1A0: shared grab | 234 | Em0010[1a0] | for message 0x9E: picks hit kind 0x29 (attacker within 90° of its yaw) or 0x28, and both sides reserve it (vt+0x14C / vt+0x150) | documented |
| `0x00B30AB0` | Em0010 vt+0x360: camera targets | 181 | Em0010[360] | registers itself (or its link) and its weapons (kinds 1..5 by object id 0x30070 / 0x30080) with the camera (`0x00E03080`) | documented |
| `0x00B30B70` | Em0010: release the held item | 121 |  | its link removed, `+0x654` = −1, `+0xFC0` = 0, effects stopped (10 / 1 frames), `+0x1740` = 0 | documented |
| `0x00B30CE0` | Em0010: can be grabbed | 29 |  | hit points > 0, not dying, not legless (`+0x1744` ≠ 1) | documented |
| `0x00B30DE0` | Em0010: hold an item | 97 |  | of class `0x01BE9DB8`: `0x00AC8A80`; `+0x654` = 0, `+0x12DC` = 600 | documented |
| `0x00B30EB0` | Em0010 exec 0xA0022: held by a partner | 606 |  | `+0xDB4` bit 8; units `0x2FF` → `0x300` (until the partner's step 4) → `0x301`; flag 10: `+0xDD8` bit 0x1000000, link released, `+0xFBC` = 900 + 60 × rand(0..20) frames; `0x302` loops back; without flag 0x1C placed on the partner | documented |
| `0x00B31530` | cEm0010Magazine vt+0x4C: update | 401 | cEm0010Magazine[4c] | takes its gun's alpha; action 0 idle / 1 drop / 2 event; once dropped the physics runs and after `+0xA60` fades out 1/30 a frame and is removed | documented |
| `0x00B316D0` | object: fall, then stop the slow sound | 165 |  | motion `DAT_0163B604`, action 2; a partner of class `0x01BE9D20` with `+0xDDC` 0x2000 stops the world slow sound (`0x00E36B50(0, 8, 0)`) | documented |
| `0x00B320B0` | Em0010 vt+0x29C | 77 | Em0010[29c] | `+0xDD4` bit 0x20 off, 0x40 on, `+0xDD8` bit 0x10000 off; when not partnered / evented and not in mode 5: `0x00A8CAB0` | documented |
| `0x00B32100` | Em0010: first-blood radio flags | 204 |  | with `+0xDD8` 0x80000, outside 0xB0008 / 0xA0020 and `+0xD44` 0x800000: the first (`DAT_01D6426C`) and second (`DAT_01D64270`) kill tests (`0x005F57D0` / `0x005F4730` / `0x005F4750`) send `0x00A884F0(1)` once each | documented |
| `0x00B321D0` | Em0010 vt+0x2D4: can be grabbed now | 217 | Em0010[2d4] | not on hold kind 0x1E, not invulnerable, no damage bits, not in 0x100005 / 0xB000A, not in mode 2, flag 0x1E clear, `+0x19B8` clear, `+0xA50` set, and `0x00416910(6)` | documented |
| `0x00B322B0` | cEm0010Weapon vt+0x40: startup | 308 | cEm0010Weapon[40] | base (`0x00A999C0`); kind 100 → collision group 2; otherwise loads its model (`0x00AA4980`), the weapon id maps (0x30031 → 0x30030 / 0x30040,0x30042 → 0x3004F), voice set-up | documented |
| `0x00B323F0` | cEm0010Weapon vt+0x44 (also Em8010 / EmC010) | 34 | Em8010Weapon[44] EmC010Weapon[44] … | base; unless kind 100: `0x00A8C820`, `0x00A944D0` | documented |
| `0x00B32420` | cEm0010Weapon vt+0x4C: update (also Em8010 / EmC010) | 245 | Em8010Weapon[4c] EmC010Weapon[4c] … | base; motions by `+0x8C0` (0 / `DAT_0163B604` / `DAT_0163B5F4`) once; when its owner is gone: vt+0x25C(−1, 0, 0) once | documented |
| `0x00B32520` | Em0010 exec 0x60007: legless | 248 |  | unit `0x36F` or `0x370` at random (`0x49F` / `0x4A0` for leg kinds 8 / 9, mirrored for 8); the held item released; `SetWait` at the end | documented |
| `0x00B32620` | Em0010 exec 0x60008: legless death | 209 |  | unit `0x372` (`0x4A1`); group message (`0x00C4D1A0`), effect `0xE4`, vanish timer 200 frames | documented |
| `0x00B32700` | Em0010 exec 0x60011 | 194 |  | unit `0x4AB`; at its end `+0x1088` = `+0x18E4` × 60 (+120), `SetWait` | documented |
| `0x00B327D0` | Em0010 exec 0x10000006..0x10000009 | 360 |  | units `0x3BF` / `0x3C3` / `0x3C7` / `0x3CB` → `+1` (looping) → `+2` | documented |
| `0x00B32950` | Em0010 exec 0x1000000A..0x1000000D: stance walk | 574 |  | unit `0x3D8` / `0x3DC` / `0x3E0` / `0x3E4`, then the blend node "KamaeMoveSlider" over three units (+1 / 0 / −1) driven by the aim `+0x1590`, then the stop unit | documented |
| `0x00B32BB0` | Em0010 exec 0x1000000F | 204 |  | unit `0x3F1` → `0x3F2` | documented |
| `0x00B32C90` | Em0010 exec 0x10000010 / 0x10000011 | 240 |  | unit `0x3F6` / `0x3FA` → `0x3F7` / `0x3FB` | documented |
| `0x00B32D90` | Em0010 exec 0x10000012 / 0x10000013: stance turn | 376 |  | unit `0x3FF` / `0x403`, then the blend node "KamaeTurnSlider" (`0x3B5` / `0x400` / `0x3B6`, or `0x3B8` / `0x404` / `0x3B9`) driven by `+0x1590` | documented |
| `0x00B32F20` | Em0010 exec 0x10000028 | 119 |  | unit `0x410` → `SetWait` | documented |
| `0x00B32FA0` | Em0010: partner of class `0x01B34EB0` | 97 |  |  | documented |
| `0x00B33010` | Em0010 exec 0x70008: evade | 346 |  | unit `0x47F`; turns; next-attack timer from `+0x18E4`; at its end `SetWait` | documented |
| `0x00B33170` | Em0010 exec 0x7000A | 141 |  | unit `0x455` (`0x461` for object `0x20150`) → `SetWait` | documented |
| `0x00B33200` | Em0010WeaponShield vt+0x40: startup | 218 | Em0010WeaponShield[40] | weapon startup, then held flags clear, 50 / 50 hit points, collision class 8, voice set-up with `0x12` and range 5 | documented |
| `0x00B332E0` | Em0010WeaponShield vt+0x4C: update | 35 | Em0010WeaponShield[4c] | weapon update; ownerless → `+0x87C` = 1 | documented |
| `0x00B33310` | Em0010RPGBullet vt+0x4C: update (also Em8010 / EmC010) | 94 | Em0010RPGBullet[4c] Em8010RPGBullet[4c] … | resolves its owner; action 0 idle / 1 fall (`0x00B2E050` / `0x00B2E0B0`) | documented |
| `0x00B33370` | Em0010: attach an object | 64 |  | links the object to its model (`0x00A8C5F0`) | documented |
| `0x00B333B0` | Em0010: linked object of class `0x01BE9D28` | 62 |  |  | documented |
| `0x00B33480` | Em0010: linked object of class `0x01BE9D30` | 62 |  |  | documented |
| `0x00B334C0` | Em0010: create the shield | 270 |  | `Em0010Shield` (`0x30090`), linked to it, hit points = battle parameter 0x4F (both), its camera id | documented |
| `0x00B335D0` | Em0010: shield object | 79 |  | the link when of class `0x01BE9D2C` | documented |
| `0x00B33820` | Em0010: path ray `Em0010UsePath` | 274 |  | a ray (filter `0x3FF001B`, 0x10) from 0.5 m above the soldier to 0.5 m above the target, result in `+0x191C` | documented |
| `0x00B33940` | Em0010: obstacle ray `Em0010Obstacle` | 270 |  | the same with filter 0x78, result in `+0x1910` | documented |
| `0x00B33C90` | Em0010: floor ray `Em0010FloorCheck` | 327 |  | reads the last result `+0x1924` (rejects a drop > 0.3 m, or 1 m when Raiden's state 8), then casts 100 m down from 2 m ahead | documented |
| `0x00B342F0` | Em0010: wall ray `Em0010PhotoFrameRouteWallCheck` | 535 |  | reads the last result (a hit on an object of a listed kind counts), then casts toward the given point with filter `0x3FF001B` | documented |
| `0x00B345B0` | Em0010: die | 278 |  | unless already: with `+0xDD4` 0x10000000 and not silent, effect 2 + `em0010_se_dmg_spark_death`; unless 0x100, vanish timer (argument s, or 240..360 frames); dying flag; held item released; effects off; effect `0x20` unless `+0x1748` | partial |
| `0x00B34920` | Em0010 think 0x120001..0x120004: Zandatsu-able | 339 |  | alive, no damage bits, not stunned / held, a step in progress, not in 0x100001: registers a Zandatsu target (`0x00C59410`: 1.5 m, 180°, 45°, 0x1001) | translated |
| `0x00B34A80` | Em0010 vt+0x13C: can be targeted | 142 | Em0010[13c] | alive, not dying, no damage bits, step > 0, no group event | documented |
| `0x00B34B10` | Em0010: stun Zandatsu target | 233 |  | in 0xA0015 (alive, no global 0x2000000): registers a target (`0x00C593A0`: 2.5 / 1.5, 0x24, 8) | translated |
| `0x00B34C00` | weapon: drop as a pick-up | 249 |  | kind 0x14; from kind 8 an item object (`0x00D7DEA0`) placed with the arguments, `0x00D771D0(0xB)`; else collision group 2 / 0xB | documented |

### Em0010 (soldiers): request, weapons, damage and reactions (0x00B34D50..0x00B3DAC0)
`0x00B39F00` is `Em0010_requestAction`: every action change of the soldier class goes through it. The object ids `0x20150` / `0x20152` are the shield / heavy soldiers, `0x20170` the armoured one (its own units `0x5xx` and the `chest_vest` / `*_shield` meshes).

| Address | Name | Bytes | Owner (vtable slot) | What it does | Status |
|---|---|---|---|---|---|
| `0x00B34D50` | Em0010: object id is `0x20170` | 16 |  |  | documented |
| `0x00B34D70` | Em0010: object id is `0x20144` / `0x20152` / `0x20170` | 39 |  |  | documented |
| `0x00B34DA0` | Em0010: link of class `0x01BE9C94` with flag bit 0 | 79 |  | the linked object's `+0x4C0` bit 0 | documented |
| `0x00B34E20` | Em0010: armour off → group message | 266 |  | when the class `0x01BE9C78` cast fails: unless area 0x3C is in mode 2, a corps message (`0x0093C1F0`) of kind 2 / 3 at random with 10 / 0.5, its `+0x1B48` = the handle; corps from `+0xBAB` (0 with `+0x4A8` 0x100, 6 with 0x200) | documented |
| `0x00B34F30` | Em0010: notice timer | 158 |  | outside events (global bits 0x2000000 / 0x40000000 / 0x8000000) and when not busy: counts `+0xBD0` by the frame time while unaware / alone, true at the argument or when the target is beyond the given distance | documented |
| `0x00B34FD0` | Em0010: play its gun's motion | 149 |  | for `0x20170` with a gun of class `0x01BE9D28`: motion (non-looping), `+0x8C0` = argument, `+0x8C4` = 1 | documented |
| `0x00B35070` | Em0010: armour piece off by hit part | 825 |  | parts 0x49..0x4D: chest (`chest_vest` or the vest flag), right / left leg (`*_leg_shield` / `*_hip_armor` + `*_leg_armor`, effects `_EFD003` / `_EFD004`), right / left arm (`*_shoulder_*` / `*_forearm_*`, `_EFD01` / `_EFD02`); each hides the meshes, shows the broken ones, plays its effect (`0x154`..`0x158` or the table `0x148`..`0x151`) and sets `+0xDDC` bits 0x40000..0x400000; the first piece plays effect `0x15B` | documented |
| `0x00B354B0` | Em0010: armour voice | 74 |  | with a voice: vt+0x344 with the armour type (0 normal, 1 `0x20150` / `0x20152`, 2 `0x20170`) | documented |
| `0x00B35500` | Em0010: release the camera link of an `0x310A1` object | 92 |  |  | documented |
| `0x00B35560` | Em0010 vt+0x2F8: remove | 115 | Em0010[2f8] | armour voice, `+0x6BC` = 1, the caution member released (`0x00940450`), hidden, removed | documented |
| `0x00B355E0` | Em0010: standing on a `0x12040` object | 230 |  | with `+0xDD8` 0x80000: the area link's contact list has an object of id `0x12040` | documented |
| `0x00B356D0` | `CardboardSlashSlot` scalar deleting destructor | 31 | CardboardSlashSlot[0] |  | middleware |
| `0x00B356F0` | Em0010 react-think 0xC0000: in the box | 465 |  | unit `0x38D`; in VR mission `0x13007` with Raiden within 7 m and `+0x19C4`: a ray `vrWallCheck` from the box to Raiden; clear → the box group message 9, `+0x19C4` = 0 | documented |
| `0x00B358D0` | Em0010 react-think 0xC0002 | 250 |  | `+0x19C0` = 1, no collision, the corps told (`0x00C4D1A0`), unit `0x393` → `0x394` | documented |
| `0x00B359E0` | Em0010 react-think 0xC0003: box death | 292 |  | hit points 0, dying, `+0xDD4` bit 0x10000000, unit `0x395`, die (`0x00B345B0`), box group message 10; 180 frames later removed | documented |
| `0x00B36020` | Em0010: armour off by remaining life | 2114 |  | for `0x20150` / `0x20152` / `0x20170` without the vest off: below the thresholds `+0x1B10..+0x1B00` × max hit points takes off all pieces, the legs and arms, or one arm | documented |
| `0x00B36870` | Em0010 exec 0xA000E | 243 |  | unit `0x1D7`; the held item dropped, the gun's motion; a shield soldier with `+0xDD8` 0x20000000 drops its RPG; `SetWait` at the end | documented |
| `0x00B36970` | Em0010 exec 0xA0015: knocked down and up | 470 |  | units `0x1DF` → `0x1E0` → `0x1E1` (`0x564..0x566` for `0x20170`, mirrored by `+0x1748` bit 0); at the end the attack timer, `SetWait`, `em0010_vo_line_action_awake` | partial |
| `0x00B36B60` | Em0010 exec 0xB0003: dissolve | 463 |  | random choices, item released, 2 frames then the dissolve effect (`0x004066F0` / `0x00406760`), 180 frames; then the corps told, effects stopped, hidden, 120 frames, removed | documented |
| `0x00B36D40` | Em0010 vt+0x44: destructor | 395 | Em0010[44] | base, caution member and group links released, the box slot (`0x00D8A1D0(0x16)`), voice, effects, area link, motion work, model, rays `+0x18EC..+0x1968`, the held object, `0x00A92A90(0x20010)` | documented |
| `0x00B374D0` | Em0010 exec 0xD: alert wait | 381 |  | unit `0x240` (`0x31` for weapon modes 2 / 3; `0x453` / `0x460` in stance 0x8000) at a random speed of 1.15 / 1.1 / 0.85 / 0.9 / 1 / 0.98 / 1.05 / 0.95; a blade soldier starts a 26-frame voice cue; `SetWait` at the end | documented |
| `0x00B37970` | Em0010 exec 0x10007: dodge back | 420 |  | unit `0x1F2`, turning, the attack timer; its gun plays `DAT_016464F8`; at the end `SetWait` and `+0x1088` = `+0x18E4` × 60 (+120); flag 0 faces the target | documented |
| `0x00B37B20` | Em0010 exec 0x1E / 0x25: hold | 339 |  | unit by weapon (`0x508` / `0x509` / `0x50A` / `0x27D`, `0x465` with a shield, `0x535`, `0x37B` / `0x576` armless, `0x366` / `0x490` legless) for 1..2 s (`+0x920`) | documented |
| `0x00B37C80` | Em0010 vt+0x19C: hit relay | 179 | Em0010[19c] | copies the hit's frame; without a part (`+0x84` = −1) vt+0x1AC; then vt+0x1A8 | documented |
| `0x00B37F40` | Em0010: fire a rocket | 414 |  | a bullet (`0x31013`, kind 0x45 / 0x15, or 0x79 / 0x18 / 0x16 by the arguments; 0x9D / 0x96 / 0x1E / 0xA00) from bone 9 toward the target with the given yaw offset, range 800, through `0x00AD3BE0`; `+0x1978` = 600 | documented |
| `0x00B380E0` | Em0010: drop the magazine | 296 |  | its gun's motion; a new `Em0010Magazine` (`0x30041`) at the gun, linked, falling (`0x00B316D0`) | documented |
| `0x00B388D0` | Em0010 exec 0x50001 | 200 |  | unit `0x37D` (`0x577` for `0x20170`, mirrored by `+0x1748` bit 1); turning (0.1, 0.01°, 5°) | documented |
| `0x00B389A0` | Em0010 exec 0x10000005: reload | 223 |  | `+0x19DC` = parameter 0x92 s + rand(parameter 0x93) s; unit `0x3BB`, the magazine dropped, effects stopped | documented |
| `0x00B38A80` | Em0010 exec 0xD0000 | 165 |  | unit `0x2A1`; its gun plays `DAT_01646514` | documented |
| `0x00B38B30` | Em0010 exec 0xD0001 | 274 |  | unit `0x2A2`; gun `DAT_0164651C`, then `DAT_0163B604`; `SetWait` | documented |
| `0x00B38C50` | Em0010 exec 0x10016 | 173 |  | unit `0x538`, gun `DAT_01646524`, facing the target; `SetWait` | documented |
| `0x00B38D00` | Em0010 exec 0x10017 | 173 |  | unit `0x539`, gun `DAT_0164652C` | documented |
| `0x00B38DB0` | Em0010 exec 0x10018 | 173 |  | unit `0x53A`, gun `DAT_01646534` | documented |
| `0x00B38E60` | Em0010 exec 0x10019 | 173 |  | unit `0x53B`, gun `DAT_0164653C` | documented |
| `0x00B38F10` | Em0010 exec 0xA0023 | 449 |  | turns at once to the target, invincible 5 frames (vt+0x220 `+0x8D8`), item released; units `0x540` → `0x541` → `0x542` (gun motions) → `SetWait` | documented |
| `0x00B390F0` | Em0010: shield lost → blade units | 351 |  | without a shield: shield soldiers take the rifle unit set (`0x292`..), others the blade set (`0x241`..); clears stance 0x8000; `SetWait` | documented |
| `0x00B39250` | Em0010WeaponShield vt+0x44 | 100 | Em0010WeaponShield[44] | frees its buffer, base weapon end | documented |
| `0x00B39F00` | `Em0010_requestAction` | 655 |  | pending ninja-run voice off, vt+0x314, flags cleared, effects stopped, model colour reset; 0x20 / 0x1F (the turn requests) are queued in `+0x1ADC` while a weapon switch (0x2000E / 0x3000C / 0x1F) runs; other requests (or damage ones `0xAxxxx` / `0xBxxxx`) go through `0x00A8CAF0` (a queued one first); the `0x20170` armour toggles two effect flags | documented |
| `0x00B3A190` | Em0010: blade in hand | 246 |  | gun of class `0x01BE9D28` linked to bone 9 (part 4), plays `DAT_0163B604`; `hand_mac` shown, `hand_mac2` / `hand_gun` hidden | documented |
| `0x00B3A290` | Em0010: gun on the back | 259 |  | link to bone `0xA00` (`0x520` for shield soldiers, part `0x32`), `DAT_0163B5F4`; `hand_mac` hidden, `hand_gun` shown | documented |
| `0x00B3A3A0` | Em0010: second weapon in hand | 214 |  | slot 2 to bone 9 (part 4), `hand_gun` shown | documented |
| `0x00B3A480` | Em0010: second weapon stowed | 328 |  | slot 2 to bone `0x520` (0 for `0x20170`, part `0x35`), `DAT_0163B5F4` (`DAT_01643658` for shield soldiers); `hand_mac` shown | documented |
| `0x00B3A5D0` | Em0010: play a motion on its gun | 133 |  | `+0x8C0` = argument, `+0x8C4` = 1 | documented |
| `0x00B3A660` | Em0010: create the RPG | 470 |  | `Em0010_RPG` (`0x31003`) linked, its second mesh hidden, stowed; magazine 1; the `Em0010RPGBullet` (`0x31004`) loaded into it | documented |
| `0x00B3A840` | Em0010: shield in hand | 131 |  | shield to bone `0xD` (slot 3, part 7), dropped state (`0x00B2DE70`), `+0xF8C` = 1 | documented |
| `0x00B3A8D0` | Em0010: shield picked up | 102 |  | `0x00B2DED0`, `+0xF8C` = 0 | documented |
| `0x00B3A940` | Em0010: create the hammer | 231 |  | `Em0010_Hammer` (`0x30080`), linked, stowed | documented |
| `0x00B3AA30` | Em0010: weapon to the hand | 363 |  | slot 0 bone 9 (part 4), or with the argument slot 4 bone `0xD` (part 7); `DAT_0163B604`; `hand_gun` hidden, `hand_mac2` / `RM_hand_mac` shown | documented |
| `0x00B3ABA0` | Em0010: weapon to the back | 353 |  | slot 0 bone `0xA00` (part `0x32`) or slot 4 `0xA01` (`0x33`), `DAT_0163B5F4`; `hand_gun` shown | documented |
| `0x00B3AD10` | Em0010: weapon switch request | 609 |  | when `+0x19D0` ≤ 0 and both weapons exist: kinds 1↔2 → `0x2000B` / `0x20009`, 6↔2 → `0x40000` / `0x40001`, 1↔3 → `0x3000A` / `0x30009`, 7↔3 → `0xD0002` / `0xD0003`; requests it, swaps the slots, `+0x19CC` = argument | documented |
| `0x00B3AF80` | Em0010: guard chance | 397 |  | blade-type weapons (1 / 5 / 6 / 7), not invulnerable, `+0x13C8` set, no global 0x20000: when not busy counts guards (`+0x1ACC` of `+0x1AC8` = parameters 0x69 + rand(0x6A), or 0x6D + rand(0x6E) for the special ids); busy: a 1-in-(parameter 0x62 / 0x66) roll | partial |
| `0x00B3B110` | Em0010: hit by a ninja / leg kind | 360 |  | for hold kind 0x10: by `+0xDCC`: kinds 1..3, 10..13, 19..26 → `0xB0002` dying; 4 / 5 / 8 / 9 → flag 5 `SetWait` (armless) or flag 6 `0xA001D`; 6 / 7 / 0x11 / 0x12 / 0x1B / 0x1E → `0xA0010` / `0xA0011`; 0xE → armless `SetWait`; 0xF → `0xA001D` | documented |
| `0x00B3B2B0` | Em0010: turn request | 327 |  | unless busy / partnered / armless: with a target, 0x24 (first) or 0x25 (again) unless already turning or in damage / scripted actions; then the corps' `0x00C27F40(6, 1800)` and `+0xD44` bit 0x4000000 | documented |
| `0x00B3B400` | Em0010: get up | 59 |  | `+0xDD4` bit 0x20000 cleared → `0xA001D`, else `0xA0011` unless legless | partial |
| `0x00B3B440` | Em0010: get up from a hold | 68 |  | as legless or armless `SetWait`, else `0xA0010` | partial |
| `0x00B3B490` | Em0010: weapons in hand by kind | 79 |  | kind 5 → `0x00B3A3A0`, kind 6 → both `0x00B3AA30`, else `0x00B3A190` | documented |
| `0x00B3B4E0` | Em0010: weapons by switch action | 220 |  | for the switch requests (`0x20009`..`0xD0003`) puts the weapons in hand / on the back; default gun on the back + second in hand | documented |
| `0x00B3B5C0` | Em0010: killed | 292 |  | armour voice, kill record (`0x00C1A1C0`), `+0xDD4` bit 0x10000000, queues cleared, hit points 0, dying; when not held: legless → `0x60008`, else `0xB0000`; then die (`0x00B345B0`) | documented |
| `0x00B3B6F0` | Em0010: hide in a box | 495 |  | `Em0010_Box` (`0x21000`) linked as part 1, `CardboardSlashSlot` registered (`0x00D89EC0(0x16)`), corps told, `hand_mac` shown, the hit bodies off; request `0xC0000` | documented |
| `0x00B3B8F0` | Em0010: leave the box | 253 |  | request `0xC0001`, the box dropped as a pick-up (1.65 / 0.35), the item `0xDEADBEEF` given, the hit bodies back, armour message | documented |
| `0x00B3BAF0` | Em0010: vanish timer | 109 |  | while `+0x15C0`: counts `+0x15BC` down unless frozen; at 0 request `0xB0002` and invincible 10 frames (vt+0x220 `+0x8D8`) | documented |
| `0x00B3BB60` | Em0010 react-think 0xC0001 | 208 |  | unit `0x38F`; flag 10: collision off, corps told, `+0x19C0` = 1; at the end `0xC0002` | documented |
| `0x00B3BC30` | Em0010: spawn `Em0010UIKnife` (`0x30030`) | 229 |  | at its position, the given motion from frame (argument s) | documented |
| `0x00B3BD20` | Em0010: spawn `Em0010UIGun` (`0x30020`) | 229 |  | same | documented |
| `0x00B3BE10` | Em0010: spawn `Em0010UIHako` (`0x21000`) | 229 |  | same | documented |
| `0x00B3BF00` | Em0010: blade move choice | 873 |  | with a target: far (> 8 m and < 30°, or > 12 m and < 45°) → `0x13` run; > 5 m in a 45° cone with a blade → `0xF`; within 3 m and the attack timer ready → `0x10000` / `0x10001` / `0x10002` (random / stance `+0xDDC` 0x20, 0x40); by the side angle `+0xA9C`: > 45° `0x18`, < −45° `0x17`, behind (> 125°) `0x16`, else `0x10` / `0x11` at random; attack interval 2.5 s | documented |
| `0x00B3C270` | Em0010: run think | 437 |  | ready blade soldier within 5 m → `0x10002`; beyond 8 m and within 30° keeps running (`0x13`); else counts `+0x924` and after 60 frames strafes `0x10` / `0x11`; `SetWait` within 4 m (2 m in stance 0x40) | documented |
| `0x00B3C430` | Em0010: strafe think | 410 |  | ready blade soldier within 6 m → attack; otherwise after 60 frames of the target out of reach: `0x1A` or `0x1B` (by `+0xFB0` / `+0xFB4`); within 2 m `0x10000` / `0x10001`, or `0x10002` in stance 0x20 | documented |
| `0x00B3C5D0` | Em0010: strafe think (2) | 384 |  | same without the `+0xFB0` / `+0xFB4` gates | documented |
| `0x00B3C750` | Em0010: approach think | 295 |  | ready within 5 m → attack (as above); beyond 5 m `SetWait` | documented |
| `0x00B3C880` | Em0010: hit flags → reactions | 409 |  | hit word `+0x90` bits: 0x10000000 → `0xA000F`, 0x8000000 → `0xA0012`, 0x2000000 → `0xA0004`, `+0x93` bit 0 → `0xA000C`, 0x800000 → `0xA0005`, 0x80000000 → `0xA0017`, 0x40000000 → `0xA0018`, 0x20000000 → `0xA0019`; kinds 0x4B / 0x4C → `0xA0014`; when dead `0xA0006` (`0xA0007` with `+0x93` bit 0) | documented |
| `0x00B3CA20` | Em0010 think 0xA0000 | 41 |  | first frame: a guard chance → `0x110001` | translated |
| `0x00B3CE80` | Em0010 exec 0xA0002: heavy flinch | 759 |  | item released, model colour 0.1; unit `0x1D5` (`0x481` in stance) pushed toward the attacker for 15 frames; at frame 20 a random choice; flag 13 next step; at its end the attack timer and `SetWait`, or `0x23` with a guard weapon | documented |
| `0x00B3D190` | Em0010 exec 0xA0003: light flinch | 362 |  | unit `0x1D0` (mirrored); at its end attack timer and `SetWait`, then within 5.5 m and 60° a slash `0x19` + rand(0..2); a guard weapon → `0x23` | documented |
| `0x00B3D300` | Em0010 exec 0xA0004: knock-back | 983 |  | yaw toward / away from the hit (`0x4C3` / `0x4C7`; `0x550` for `0x20170`), push ±0.1 along its facing; `0x4C4` / `0x4C8` sliding until it lands (vt+0x324), `0x4C5` / `0x4C9`; at the end leg-kind reactions (`0x00B3B110`) or get up | documented |
| `0x00B3D700` | Em0010 react-think 0xA0012 / think 0xA0005 / 0xA0012 | 82 |  | `+0x1764` clear → vt+0x1F0(0); in step 3 a landing test (vt+0x320, 1/15) → `0xA0009` | partial |
| `0x00B3D760` | Em0010 exec 0xA0005 / 0xA0012: launched | 451 |  | unit `0x1A7` (`0x54C`), launch speeds from parameters 0x47 / 0x48 (0x52 / 0x53 for 0xA0012), invincible 8 frames (vt+0x220 `+0x8D8`); `0x1A8` (`0x54D`) in the air; landing → `0xA0009` | partial |
| `0x00B3D940` | Em0010 exec 0xA0006: dead launch | 296 |  | `+0xDB4` bit 8; unit `0x1E3` or `0x1E4` (mirrored), speeds from parameters 0x4B / 0x4C (−0.3 when `+0x13A4`); → `0xA0008` | documented |
| `0x00B3DA70` | Em0010 think 0xA0007 | 70 |  | `+0x1764` clear → vt+0x1F0(0); landing → `0xA0009` | documented |
| `0x00B3DAC0` | Em0010 exec 0xA0007: dead launch (2) | 252 |  | unit `0x1A8`, the same speeds → `0xA0008` | documented |

### Em0010 (soldiers): reactions, deaths, patrol, weapon switches, grabs (0x00B3DBC0..0x00B490E0)

| Address | Name | Bytes | Owner (vtable slot) | What it does | Status |
|---|---|---|---|---|---|
| `0x00B3DBC0` | Em0010 exec 0xA0008: falling dead | 87 |  | item released; on landing (vt+0x320, 1/15) → `0xA0009` | documented |
| `0x00B3DC20` | Em0010 exec 0xA0009: landing | 346 |  | unit `0x1A9` (`0x54E`; mirrored); at its end the attack timer from `+0x18E4`, leg-kind reactions, or (when dying) a hold step, else get up | partial |
| `0x00B3DD80` | Em0010 think 0xA000A | 41 |  | first frame: guard chance → `0x110001` | translated |
| `0x00B3DFA0` | Em0010 exec 0xA000B | 201 |  | unit `0x1DF` (`0x564`) → `0xA0015` (step 2) | translated |
| `0x00B3E070` | Em0010 exec 0xA000C: thrown | 267 |  | unit `0x1AD` (mirrored), model colour reset, ninja-run voice off, item released; at its end get up (hold) or the dying step | partial |
| `0x00B3E180` | Em0010 exec 0xA000D: stunned | 786 |  | hit-stop flags 4 / 0x78; unit `0x1BE`, effect `+0x15CC`, the corps' `0x00C27F40(5, 1800)`; `0x1BF` for 300 frames, its effect changed (200 → 0xCA, 0xC9 → 0xCB); `0x1C0` → `SetWait`; a second stun plays `0x1C2` 300 frames then gets up | documented |
| `0x00B3E4C0` | Em0010 exec 0xA000F | 230 |  | unit `0x1D9` (`0x554`), then leg-kind reactions or get up | partial |
| `0x00B3E5B0` | Em0010 exec 0xA0010 / 0xA0011: get up | 386 |  | unit `0x1AB` (0xA0010) / `0x1AA` (`0x557`); at its end attack timer; a ready blade soldier within 2.5 m strikes back: `0x10001` beyond 60°, `0x10005` beyond 120°; guard weapons → `0x23` | partial |
| `0x00B3E740` | Em0010 exec 0xA0013 / 0xA0019: blown away | 838 |  | 0xA0019: units `0x4CB` (yaw turned from the hit) → `0x4CC` in the air → `0x4CD` with effect `0x3D`; 0xA0013: unit `0x1DD` at 2× with `+0x894` = 0.01, effect `0x3D` on landing; then leg-kind reactions / get up | partial |
| `0x00B3EAC0` | Em0010 exec 0xA0014: lifted | 273 |  | unit `0x1DB` (`0x555`), rising 0.05 × dt while held up (`0x00A8E520`); at its end attack timer, leg-kind reactions or get up | partial |
| `0x00B3EBE0` | Em0010 exec 0xA0016: caught | 222 |  | `+0x19A8` = 1; unit `0x309`; when released (vt+0x190 false): `SetWait`, invincible 4 frames (vt+0x220 `+0x8D8`), `+0x914` = π, request `0xA0004` | documented |
| `0x00B3ECC0` | Em0010 exec 0xA0017 | 172 |  | unit `0x191`, then leg-kind reactions or get up (hold) | partial |
| `0x00B3ED70` | Em0010 exec 0xA0018 | 172 |  | unit `0x192`, the same | partial |
| `0x00B3F320` | Em0010 exec 0xB0000: death | 938 |  | death unit by the hit kind `+0xDC8` and direction `+0x13CC`: 1 → `0x1B0`..`0x1B2` (`0x55A`.. armoured; `0x4A1` armless), 2 → `0x1B4` / `0x1B6` / `0x1B7` / `0x1B9` (or `0x192`), 3 → `0x364`, 10 / 0x17 → `0x4D7`, 0xB / 0x18 → `0x4D6`, 0xD → `0x4DB`, 0x13..0x16 → `0x4F0`..`0x4F2`, else `0x4DC`, at 0.9..1.2 speed; die (`0x00B345B0`), 0..60 frames; at the end effects stopped, `+0x6BC` = 1; 180 frames, then `0xB000B` when bit 0x100 or removed | documented |
| `0x00B3F750` | Em0010 exec 0xB0001: death (front / back) | 471 |  | unit `0x1BB` or `0x1BC` (`0x1BC` when the hit came from within 90°), colour reset, die; then as 0xB0000 | documented |
| `0x00B3F9E0` | Em0010 exec 0xB0004: fade after a cut | 377 |  | dying; item released, effects stopped, 60 frames, corps told, its hit body off; then alpha −1/90 a frame and removed (`0x20010` message); `0xB000B` when bit 0x100 | documented |
| `0x00B3FB60` | Em0010: request 6 on its camera link | 50 |  |  | documented |
| `0x00B3FBA0` | Em0010 vt+0x108: start routine | 138 | Em0010[108] | by the argument: 0 → `0xB`, 1 → `0x23`, 2 → `0x13`, 3 → blade in hand and `SetWait`; others `SetWait` with a message | documented |
| `0x00B3FC40` | Em0010 vt+0x264: placement | 705 | Em0010[264] | base; copies the `SetInfo` route (`+0xB84` → `+0x1710`); the set id (`0x00AA0BA0`); with a route (`SetRtn` ≠ −1) and not stand-alone, action 0 (patrol) and `+0xDD4` bit 0x80; path routine `0x100005`; `SetType` 1: 300 + 45 × `Free` frames; caution set-up; with set flag 0x10000 and the item not taken: the "found item" effect `0x17C`, hit bodies in mode 8, a damage scale from parameters 0xB4 / 0xB5 / 0xB6 | documented |
| `0x00B40880` | Em0010 vt+0x150: start a grab | 337 | Em0010[150] | takes hit kind 0x28 / 0x29 → `0xA0022` (0 / 6); 0x24 → `0xA000E`; 0x25 / 0x26 / 0x27 → hold the item and `0xB0005` / `0xB0006` / `0xB0007` (`0xB0008` / `0xB0009` with global 0x20000); `+0xDD8` bit 0x8000000 | documented |
| `0x00B409E0` | Em0010 exec 0x100000: drop in | 260 |  | `+0xDD4` 0x800002 / 0x4000; unit `0x2D4`; area link message 4; at its end the position saved and `0x23` (route kind 5) or `SetWait` / `0x13` | documented |
| `0x00B40DD0` | Em0010 exec 0x100002: jump down | 760 |  | unit `0x2D6` with effect `0xFF` → `0x2D7` until landing (vt+0x320), `+0x894` −0.02 × dt a frame → `0x2D8`; effects stopped; the armour effect flags; then `0x23` / `0x13` | documented |
| `0x00B410E0` | Em0010 think 0x100003: walk | 669 |  | ready blade soldier within 5 m: `0x10002`, or `0x10000` within 2 m (`0x10005` from behind), `0x10001` within 2.5 m beyond 60°; guard weapons: slash `0x19..0x1B` or `0x1C..0x1D`, or `0x110001`; else strafe after 60 frames; `SetWait` within 4 m | documented |
| `0x00B41380` | Em0010 exec 0x100004: drop from above | 658 |  | units `0x4BD` → `0x4BE` (until landing, 1/30) → `0x4BF` (`0x4C0` for `SetType` 9 blade); flag 0x30 puts the blade in hand; then `0x23` (route 5), action 0 with a route, or `SetWait`; `SetType` 9 sets `+0x19D0` from parameter 0x71 | documented |
| `0x00B41630` | Em0010 think 0: patrol | 160 |  | camera link of `0x310A1` → request 6; `+0x1B18` → `0x1000A`; group event with a held weapon → `0x23` | documented |
| `0x00B416D0` | Em0010 exec 0: patrol walk | 514 |  | unit `0x1FF` (`0x525`; `0x3D` rifle; `0x468` shield) once; follows the route point `+0x1750` (`0x00A8D790`); arriving within 1.5 m of the point or at a stop (`0x00C9DB20`, `0x00A97E60`) requests 1; turns (0.1, 0.01°, 2°) | translated |
| `0x00B418E0` | Em0010 think 1 | 68 |  | camera link → request 6 | documented |
| `0x00B41930` | Em0010 exec 1: patrol stop | 471 |  | unit `0x2E7` / `0x2E3` / `0x2E5` (rifle, random; `0x2E4` 1 in 20 out of combat; `0x454` shield; 5 default); at its end next route point, back to 0 when the stop's move is done (`0x00A82E60`), else `0xC0005` | documented |
| `0x00B41B10` | Em0010 think 0xA | 156 |  | when told (`+0xDD4` bit 4): Raiden's tests 4 → `0x27`, 3 → `0x26` (queued 10); within 10 m `SetWait` | documented |
| `0x00B41BB0` | Em0010 think 7: alert walk | 250 |  | camera link → 6; aim tests → `0x120000` / `0x120004` / `0x120001` (queued 7); `+0x1B18` → `0x1000A` | documented |
| `0x00B41CB0` | Em0010 exec 7: walk to a point | 574 |  | unit `0x1FF` (`0x3D` / `0x119` / `0x524` / `0x468`); arriving within 1 m: end of the route → turn to `+0x16F4` and `SetWait` (or `0x23` for `SetType` 0xB guns); turning (0.1, 0.01°, 2° or 15°) | documented |
| `0x00B41EF0` | Em0010 think 2 | 68 |  | camera link → 6 | documented |
| `0x00B41F40` | Em0010 exec 2: look around | 275 |  | unit `0x2E3` (or `0x2E7` at caution 2); at its end below caution 2 → walk 7 to `+0x1750` | documented |
| `0x00B42060` | Em0010 think 3 | 68 |  | camera link → 6 | documented |
| `0x00B420B0` | Em0010 exec 3 | 200 |  | unit `0x2E9`; at its end with the stop done → 2 | documented |
| `0x00B42180` | Em0010 think 4: notice | 170 |  | first frame `+0x13A0`; aim tests → `0x120000` / `0x120001` / `0x120004` (queued 4) | documented |
| `0x00B42230` | Em0010 exec 4: notice turn | 867 |  | turn unit by the side of `+0x16C0`: `0x28`..`0x2B` (rifle `0x8A`); `em0010_vo_line_nortice1` or `_action_nortice`; then `0x2C` (`0x8E` / `0x463`) walking until within 1 m, `0x2D` (`0x8F`); shield stance → 5 | documented |
| `0x00B425B0` | Em0010 think 6: follow the camera link | 309 |  | within 2 m of the link object with `+0x1960` and no `+0x1B64`: step on, `+0x940` = 1, walk 7 to the route point | documented |
| `0x00B426F0` | Em0010 exec 6: inspect an object | 1114 |  | walks to the camera link object (unit `0x1FF` / `0x3D` / `0x119` / `0x524`), within 1 m: units `0x30D` → `0x30E` → `0x30F` (or `0x312`..`0x314`), 1800 frames while the link exists, `0x310` / `0x315`; then walk 7 back to the route | documented |
| `0x00B42B80` | Em0010 think 0xB | 159 |  | camera link → 6; with `+0x13B8` and a step: stop done + route → 0; group event + held weapon → `0x23` | documented |
| `0x00B42C20` | Em0010 think 0xC | 243 |  | as 0xD (Raiden behind or 9 m: step 4) plus camera link → 6 and stop done → 0 | documented |
| `0x00B42D20` | Em0010 exec 0x110002: guard hold | 354 |  | unit `+0x199C`, 60 frames, a −0.2 m push along its yaw, effects off, invincible 5 frames (vt+0x220 `+0x8D8`); then `0x110001` with `+0xDD8` bit 0x2000 | partial |
| `0x00B42E90` | Em0010 exec 0x110003: guard turn | 317 |  | unit `+0x199E`, turns at once, invincible 5 frames (vt+0x220 `+0x8D8`), gun motion; at its end `SetWait`; flag 10 → `0x10003` | partial |
| `0x00B43350` | Em0010 think 0x16 | 154 |  | camera link of class `0x01BE9C94` with bit 0: its position into `+0x960`, `+0xDD8` bit 0x40000000, request `0x19` | documented |
| `0x00B433F0` | Em0010 think 0x17 | 154 |  | same | documented |
| `0x00B43490` | Em0010 think 0x18 | 154 |  | same | documented |
| `0x00B43640` | Em0010 exec 0x120000: jump down a ledge | 518 |  | units `0x50E` (turning 10°) → `0x50F` → in the air until landing (1/15) → `0x510` (`0x00C70800`); then leg-kind reactions, the queued request or `SetWait` | translated |
| `0x00B43870` | Em0010 exec 0x120001..0x120003: drop | 1246 |  | units `0x2D6` → `0x2D7` → `0x2D8`; 0x120002 follows path `+0x1AB0` at 0.15; others drift 0.06 a frame forward until landing; armour effect flags; queued request or `SetWait`; 0x120001 faces `+0x1A40` | documented |
| `0x00B43D70` | Em0010 exec 0x120004: jump up a ledge | 1091 |  | blend "JUMPUP" over units `0x518` / `0x51D` by the height (3..7 m → 0..1); unit `0x517` first, then eases toward `+0x1A40` (0.025 a frame, or 2 % steps when Raiden's test 8), landing → `0x519` | documented |
| `0x00B441E0` | Em0010 exec 0x24: turn start | 362 |  | hold unit by weapon (`0x513` / `0x514` / `0x56E` / `0x465` / `0x37B` / `0x576` / `0x366` / `0x490`); drops the RPG flag; `+0xDD8` bit 0x2000000; hit-stop 1 / 0x78; → `0x25` | documented |
| `0x00B44350` | Em0010 exec 0x26: jump back | 483 |  | units `0x1B` → `0x1C` (until landing) → `0x1D` (`0x5B2..0x5B4`); then the queued request or `SetWait` | documented |
| `0x00B44550` | Em0010 exec 0x27 | 232 |  | unit `0x19` (`0x92` rifle); `0x20170` stops the world slow sound; then queued request or `SetWait` | documented |
| `0x00B44E80` | Em0010 exec 0x1000A: shout | 281 |  | unit `0x9E`; at its end `SetWait` (global 0x20000: `0x20005` or the queued request) | documented |
| `0x00B44FA0` | Em0010 exec 0x1000C: RPG fire | 793 |  | unit `+0x19A6` (60 frames, line check of the target's area `+0x818`), unit `0x1F9` (`0x9A`); flag 8 fires a rocket (−18° / 6° / 22.8 or −45° / 0 / 18 at random); flag 15 aborts on a lost line; then `+0x197E` 60 frames; reload `0x1E` or again | documented |
| `0x00B452E0` | Em0010 exec 0x1F / 0x23: draw the weapon | 859 |  | swaps weapons by range (blade within 5 m / gun beyond); draw unit by weapon (`0x4AE`, `0x269` / `0x26B` for kind 6 with timers 43 / 81, blade `0x240` with a 26 / 49-frame cue, rifle `0x31` / `0x4BA`, `0x4B1` hammer, shield `0x4B4` / `0x460`, armoured `0x522` / `0x4B7`); `+0x19D0` from parameter 0x71; `SetWait` at the end | documented |
| `0x00B45640` | Em0010 exec 0x20: sheathe | 625 |  | unit `0x4AF` (kind 6 `0x26A` 69 / 48 frames, rifle `0x33`, hammer `0x4B2` 209, shield `0x455` / `0x4B5` / `0x461`, armoured `0x4B8` 214); `+0xFA4` = 1; then walk 7 to the route point | documented |
| `0x00B458C0` | Em0010 think 0x1E | 150 |  | without a lost line: with a target and `+0x1914` (not set flag 0x400000) → `0x1000C`, else `SetWait`; a different area → `0x14` | documented |
| `0x00B45960` | Em0010 exec 0x21 | 311 |  | hold unit; at its end move 0x22 toward the target (unless `+0xDDA` bit 0) | documented |
| `0x00B45AA0` | Em0010 think 0x22 | 121 |  | aim tests → `0x120000` / `0x120004` / `0x120001` | documented |
| `0x00B45B20` | Em0010 exec 0x22: walk to the target | 308 |  | unit `0x503` / `0x504` / `0x505` / `0x468`; within 1.5 m of `+0x16C0` → 0x21; with a target `SetWait` | documented |
| `0x00B45DC0` | Em0010 vt+0x1A4: message | 501 | Em0010[1a4] | 0x95..0x99 (bit 4): drop the link → `0x60007` legless or `0xA0002`; 0x9F / 0xA0: the shield bash chain `0x10015` (count = parameters 0x59 + rand(0x5A)) or its hit / end flags; shield soldiers counter with `0x19`, `0x10015` or `0x110001`; `0x20170` → `0x110002` | documented |
| `0x00B45FD0` | Em0010: footstep camera events | 620 |  | on foot contact (`+0x598` / `+0x594` or flags 0x11 / 0x12) at bones 0x11 / 0x15: a ray `em0010_foot` 1 m up to 5 m down, the camera's foot event (`0x00E00B40(0x20010)`) | documented |
| `0x00B46240` | Em0010: draw if empty-handed | 80 |  | blade kind and nothing in hand: `0x23`, effects stopped | documented |
| `0x00B46290` | Em0010: blade timer | 79 |  | `+0xF6C` counts down; at 0 blade in hand or on the back | documented |
| `0x00B462E0` | Em0010: second weapon timer | 89 |  | `+0xF7C`; at 0 in hand or stowed | documented |
| `0x00B46340` | Em0010: two-weapon timers | 168 |  | `+0xF94` / `+0xF98`: each weapon to the hand or the back | documented |
| `0x00B463F0` | Em0010: idle think | 195 |  | camera link → 6; stop done + route → 0; group event + held weapon → `0x23` | documented |
| `0x00B46620` | Em0010 exec 0x20009: rifle → blade | 259 |  | unit `0xF`, gun motion `DAT_016457EC`; flags 0x30 / 0x31 move the weapons; then the queued action or `0xE` | documented |
| `0x00B46730` | Em0010 exec 0x2000A | 347 |  | unit `0x12`, timers 49 / 24, gun motion; → `0xE` | documented |
| `0x00B46890` | Em0010 exec 0x2000B: blade → rifle | 262 |  | unit `0x10`; → queued or `0x20000` | documented |
| `0x00B469A0` | Em0010 exec 0x2000C | 264 |  | unit `0x13`, timers 67 / 96; → `0x20000` | documented |
| `0x00B46C90` | Em0010: event camera on its link | 140 |  |  | documented |
| `0x00B47060` | Em0010: caution think | 159 |  | camera link → 6; caution 1 + route → 0; caution 4 + held → `0x1F` | documented |
| `0x00B473F0` | Em0010 exec 0x30009: hammer → blade | 259 |  | unit `0x16`; → `0xE` | documented |
| `0x00B47500` | Em0010 exec 0x3000A: blade → hammer | 260 |  | unit `0x15`; → `0x30000` | documented |
| `0x00B47C80` | Em0010 think 0xA0022 | 167 |  | without the holding partner (`0x01BE9DB8`) `SetWait`; partner not in `0x10B` → `0xA0001` | documented |
| `0x00B47D30` | Em0010 exec 0xB0005 / 0xB0006: Zandatsu'd | 1747 |  | unit `0x335` (`0x34A` shield, `0x34E` armoured; `0x345` / `0x353` / `0x357` for 0xB0006) placed on Raiden; dying, kill record, hit points 0; flag 0x19 effect `0x104`; flag 0x1F strips the armour; `0x337`.. second unit; at its end `0xB0004` | documented |
| `0x00B48420` | Em0010 exec 0xB0007: grabbed and thrown | 2713 |  | units `0x33D` → `0x33F` placed on Raiden until flag 0x1C; armour pieces fly off on flags 0x35..0x37; at the end the hit body back (1.9 / 0.5), `0xB0002` dying, or vanish when `+0xDD8` 0x1000 | documented |
| `0x00B48F90` | Em0010 vt+0x2A0: found | 321 | Em0010[2a0] | stops the hunt flags; unless busy: from the notice (8) → 9, RPG → `0xD0001`, `SetWait` or `0x1F`; first find: `em0010_vo_line_found_1st` | documented |
| `0x00B490E0` | Em0010 vt+0x2A4: lost | 272 | Em0010[2a4] | `+0xDD4` 0x20; legless → `0xB000A`; otherwise sheathe (`0x20`) and walk 7 to the route point | documented |

### Em0010 (soldiers): legless / armless modes, partner, shield (0x00B491F0..0x00B4C8D0)

| Address | Name | Bytes | Owner (vtable slot) | What it does | Status |
|---|---|---|---|---|---|
| `0x00B491F0` | Em0010 vt+0x2A8: lost (hunt) | 124 | Em0010[2a8] | `+0xDD4` 0x20; legless → `0xB000A`; set flag 0x100000 → `+0xDD8` bit 0x80000000; area-linked → `0xC0007`; then `0x21` | documented |
| `0x00B49270` | Em0010: legless think | 429 |  | gives up (`0xB000A`) after the notice timer (`+0x1B1C` / `+0x1B20`); unless turning: beyond 2 m with the hold over → `0x60001` crawl; blade within 3 m / 45° → `0x60002`; rifle within 3 m / 30° → `0x60003`; side turns `0x6000A` / `0x60009` beyond ±30° (±50° for kinds 8 / 9) | documented |
| `0x00B49420` | Em0010 exec 0x60000: legless wait | 223 |  | unit `0x366` (`0x490` kinds 8 / 9, mirrored for 8); weapon in hand; 60-frame hold | documented |
| `0x00B49500` | Em0010: legless think (2) | 399 |  | as `0x00B49270` with the rifle range 10 m and `0x60000` within 2 m | documented |
| `0x00B49690` | Em0010 exec 0x60003: legless aim | 174 |  | unit `0x36A` (`0x49A` / `0x494`) → `0x60004` | documented |
| `0x00B49740` | Em0010: legless rifle think | 257 |  | rifle with the attack timer ready: within 10 m and 30° (45° for kinds 8 / 9) and no `+0x196C` → `0x60006` fire; beyond 11 m or 31° / 46° → `0x60005` | documented |
| `0x00B49850` | Em0010: legless empty | 51 |  | magazine 0 → `0x60004`, `+0x1088` = 30 | documented |
| `0x00B49890` | Em0010 exec 0x60006: legless fire | 465 |  | unit `0x36B` (`0x49B` / `0x495`); 60..180 frames; 50 frames, then 15 rounds 6 frames apart (layer `0x00B2C180`, bullet at the target `0x00B38210`) with the event camera; → `0x60004` | documented |
| `0x00B49AA0` | Em0010 exec 0x6000B: legless knock-back | 688 |  | yaw from the attacker; units `0x4D3` → `0x4C4` (until landing) → `0x4C5` (kinds 8 / 9: `0x4CF` / `0x4D0` / `0x4D1`); then leg-kind reactions or get up | documented |
| `0x00B49D70` | Em0010 exec 0x6000C: legless launched | 418 |  | unit `0x4A7`, speeds from parameters 0x47 / 0x48, invincible 8 frames (vt+0x220 `+0x8D8`), `0x4A8` in the air; landing → `0x60010` | documented |
| `0x00B49F30` | Em0010 exec 0x6000D: legless dead launch | 274 |  | unit `0x1E3` / `0x1E4`, parameters 0x4B / 0x4C → `0x6000F` | documented |
| `0x00B4A050` | Em0010 exec 0x6000E | 257 |  | unit `0x4A8`, parameters 0x4B / 0x4C → `0x6000F` | documented |
| `0x00B4A160` | Em0010 exec 0x6000F | 80 |  | landing (1/15) → `0x60010` | documented |
| `0x00B4A1B0` | Em0010 exec 0x60010: legless landing | 291 |  | unit `0x4A9`; then leg-kind reactions, attack timer, get up | documented |
| `0x00B4A2E0` | Em0010 exec 0x60012: legless stun | 431 |  | unit `0x1C3` (`0x1C4` kinds 8 / 9) with effect `+0x15CC` for 300 frames → `SetWait`; again: `0x1C2` 300 frames → get up | documented |
| `0x00B4A4B0` | Em0010: armless think | 489 |  | gives up after the notice timer; beyond 1.5 m with the hold over or behind (> 90°) → `0x50001`; not armoured: blade within 3 m / 45° → `0x50002`; rifle within 10 m / 100° → `0x50003`, else within 2 m `0x50007`; armoured within 3 m / 45° → `0x1001A` | documented |
| `0x00B4A6A0` | Em0010 exec 0x50000: armless wait | 244 |  | unit `0x37B` (`0x576`), mirrored by `+0x1748` bit 1; weapon in hand; 60-frame hold | documented |
| `0x00B4A7A0` | Em0010: armless think (2) | 372 |  | the same choices without the turn-around | documented |
| `0x00B4A920` | Em0010 exec 0x50003: armless aim | 215 |  | unit `0x381` → `0x50004`; turning on flag 0 | documented |
| `0x00B4AA00` | Em0010: armless rifle think | 352 |  | aim `+0x1590` eased toward the target pitch × 4/π; rifle with the timer ready: within 10 m / 45° and no `+0x196C` → `0x50006`; beyond 11 m or 46° → `0x50005` | documented |
| `0x00B4AC10` | Em0010 exec 0x50006: armless fire | 483 |  | blend "HAIZURI ASS FIRE" (`0x386` / `0x382` / `0x385`); 60..180 frames; 15 rounds 6 frames apart (layer `0x00B2C4F0`) at the target; → `0x50004` | documented |
| `0x00B4AE90` | Em0010: released from a partner | 229 |  | hold kind 0x10 reactions; yaw from the partner; link and collision restored (`0x00A93090(6)`), `+0xDDC` bit 0x2000 cleared; voice told | documented |
| `0x00B4AF80` | Em0010 exec 0x10000014 / 0x10000015: partner fire | 282 |  | unit `0x41A` / `0x41B`, gun motion; flag 10 fires a rocket (−45°, the partner's yaw, 6) | documented |
| `0x00B4B0A0` | Em0010 exec 0x10000026 | 320 |  | unit `0x40D` (`0x412` unless weapon kind 1 / 6) → `0x40E` / `0x413` → `0x10000027` | documented |
| `0x00B4B1F0` | Em0010 exec 0x10000027: fall | 301 |  | unit `0x40F`, `+0x894` = −0.03 × dt, drifting 0.05 × dt forward (non-blade); landing → `0x10000028` | documented |
| `0x00B4B320` | Em0010 exec 0x1000002A: partner death | 365 |  | units `0x43F` → `0x440` → `0x441` (`0x00AA4120`) → `0xB0000` | documented |
| `0x00B4B4B0` | Em0010 exec 0x10000024 / 0x10000029 | 225 |  | unit `0x443`; at its end or on landing: link released, voice told, `0xA0005` | documented |
| `0x00B4B5A0` | Em0010: rifle layer burst | 373 |  | first call 50 frames with the event camera; then one round each 6 frames on layer 2 (unit `0x3BC`) while the magazine lasts; empty: attack timer 1..3 s (+2 s), magazine refilled from `+0x12D4`, true | documented |
| `0x00B4B720` | Em0010 exec 0x10010..0x10013: combo slashes | 868 |  | units `0x2AC`..`0x2AF` → `0x2A8`..`0x2AB`; flag 15 within 4.5 m and 45° chains 0x10010 → `0x2BB` → 0x10012, 0x10011 → `0x2BC` → 0x10013, 0x10012 → `0x2BD` → 0x10013; otherwise attack timer 0..1 s and `SetWait`; turning (0.2, 0.1°, 10°) | documented |
| `0x00B4BAA0` | Em0010 exec 0xD0002 | 175 |  | unit `0x2A4`, second weapon in hand, gun motion; flag 0x30 gun on the back; `SetWait` | documented |
| `0x00B4BB50` | Em0010 exec 0xD0003 | 175 |  | unit `0x2A5`, second weapon stowed; flag 0x30 blade in hand; `SetWait` | documented |
| `0x00B4BC00` | Em0010 exec 0x40000 | 255 |  | unit `0x28E`, timers 58 / 36 / 70; → `0x20000` | documented |
| `0x00B4BD00` | Em0010 exec 0x40001 | 246 |  | unit `0x28F`, timers 72 / 72 / 33; → `0xE` | documented |
| `0x00B4BE30` | Em0010: shield walk think | 329 |  | not in mode 2: a ready soldier within 4 m → `0x10002`; strafes `0x11` / `0x10` (by `+0xFB4` / `+0xFB0`) after 30 frames; `SetWait` within 2 m | documented |
| `0x00B4BF80` | Em0010 exec 0x7000B: walk to the shield | 369 |  | unit `+0x198A`; walks to the dropped shield's bone 0; within 1 m → `0x7000C` | documented |
| `0x00B4C100` | Em0010 exec 0x7000C: pick up the shield | 237 |  | unit `0x485`; flag 10 shield in hand and the shield unit set (`0x454`..); `SetWait` | documented |
| `0x00B4C1F0` | Em0010: shield lost | 303 |  | alive, not dying, not in 0xBxxxx: drops the shield's link; when it was in hand `0x7000D`; second weapon cleared; shield soldiers take the rifle set, others the blade set; stance 0x8000 off | documented |
| `0x00B4C320` | Em0010: shield hit | 112 |  | with the shield in hand outside `0x110001`: hit relay (vt+0x198 kind 3) and `0x110001` | documented |
| `0x00B4C390` | Em0010WeaponShield vt+0x30: removed | 91 | Em0010WeaponShield[30] | its owner (class `0x01BE9D20`) loses the shield | documented |
| `0x00B4C3F0` | Em0010WeaponShield: take a hit | 312 |  | ignores kinds 0 / 1 / 2 / 0x1B0 / 0x147; hit points −= damage, relays to the owner; below half `+0x8D0` = 1; kind 0x4F breaks it; at 0 the owner loses it and it is removed, else the owner blocks | documented |

### Em0010 (soldiers): startup, hit handler, per-frame, think dispatchers (0x00B4C8D0..0x00B59580)
`0x00B53390` is `Em0010_startup` (vt+0x40) and `0x00B4F530` the hit handler of the armoured / shield soldiers (`0x00B53330` picks it for `0x20170`, else `0x00B4DDD0`); `0x00B52E40` / `0x00B530A0` are the react-think / think dispatchers listed in `en/em_map.txt`.

| Address | Name | Bytes | Owner (vtable slot) | What it does | Status |
|---|---|---|---|---|---|
| `0x00B4C8D0` | Em0010 vt+0x258: take a weapon | 960 | Em0010[258] | from a weapon object (class `0x01BE9CA0`): slot 0 blade (kind 1 / 7 `0x30070` / 6 `0x30060`), 1 / 2 gun (3; 2 for `0x30040` / `0x30042`; 5 hammer `0x30080`), 3 shield, 4 the second blade (kind 6); linked to the hand (bone 9 / `0xD`) or the back, the partner's kind decides the slot | documented |
| `0x00B4CCB0` | Em0010 vt+0x340 | 40 | Em0010[340] | base; with `+0xBFC` set prints a message and is killed (`0x00B3B5C0`) | documented |
| `0x00B4CCE0` | Em0010 exec 0xC0005: walk the route | 311 |  | unit `0x4D` (`0x00AA4120`); toward the route point; at a stop → `0xC0006`; turns (0.1, 0.01°, 15°) | documented |
| `0x00B4CE20` | Em0010 exec 0xC0006 | 219 |  | unit `0x509`; then (from 0xC0007) walk 0xC0008 to the next point, or back to `0xC0005` | documented |
| `0x00B4CF00` | Em0010 exec 0xC0008 | 277 |  | unit `0x4D` at 0.8..1.2 speed; within 1.5 m of `+0x16C0` → `0xC0005` | documented |
| `0x00B4D020` | Em0010: create the blade | 276 |  | `Em0010_Blade` (`0x30030`; `0x30070` shield soldiers, `0x30031` for `0x20160`), linked, on the back | documented |
| `0x00B4D140` | Em0010: create the rifle | 530 |  | `Em0010_Assault` (`0x30040` / `0x30042`), stowed; magazine = parameter 0x9B; an `Em0010Magazine` (`0x30041`) linked into it | documented |
| `0x00B4D360` | Em0010: create a second blade | 298 |  | `Em0010_Blade` (`0x30060`) or `Em0010_SmallBlade` (`0x30050`), on the back | documented |
| `0x00B4D490` | Em0010: jump path | 1287 |  | builds a 4-point path (start, two control points one sixth along at mid height + clamp(distance / 3, min, max), end; lower when the end is 5 m below) and fits it (`0x00A5E090`) | documented |
| `0x00B4D9A0` | CardboardSlashSlot vt+0x18: box cut | 106 | CardboardSlashSlot[18] | for message 0x16 of class `0x01DC53D8` with a box: the box dropped (`vt+0xD8(1)`) and the soldier leaves it (`0x00B3B8F0`) | documented |
| `0x00B4DA50` | Em0010: start sitting (`SetInfo` motion 0x14) | 509 |  | alpha mode, the object table (`0x20012` / `0x2014F`), a motion `DAT_016A0ECC` from frame (`+0x4A4` − 4) / 60; `saya_Double` hidden; `0x20160` hides `_face_A` / `_face_C`; props by kind 4 / 5 / 8 (knife / gun / box UI objects); hands shown by kind; `rifle_ATT` hidden | documented |
| `0x00B4DC70` | Em0010: run think (shield) | 321 |  | ready within 4 m with stance 0x20 and `+0x940` → `0x10002`; strafe after 30 frames; `SetWait` within 2 m | documented |
| `0x00B4F530` | Em0010: hit handler (armoured / shield) | 5339 |  | ignores kinds 0 / 1 / 2 / 0x1B0 / 0x147; damage 0 while `+0x15B4` > 0, for 0x9D and flag 0x10; global 0x2000000 skips; 0x93 → relay 0x40000; 0x92 strips all armour; guard stance (0x110001..3) facing the hit blocks: hit-stop, `0x110002` / `0x110003` / `0xA000B`, battle parameter 0x56 hit-stop; guard roll for kinds 0x4A..0x4C and 0x10 / 0x30..0x35 by difficulty; damage (vt+0x30C), armour by life (`0x00B36020`); death: kill record or the cut vanish (`+0x90` bits 0x12000), `0xB0000` / hit-flag deaths / legless `0x60008`; alive: flag 2 strips armour, a stagger count (`+0x1B44` vs `+0x1B40`) → `0xA0001`, a stun meter (`+0x1B38` vs `+0x1B3C`) → `0xA0015`; then reactions by kind / flags (0x42 / 0x63 / 0x44 → `0xA000A`, 0x3B → `0xA0017`, 0x3E → `0xA0018`, 0x46 → `0xA0012`, 0x34 / 0x40 → `0xA000F`, flag words → `0xA0004` / `0xA0005` / `0xA000C` / `0xA000D` (stun, 5 hits of kind 0x54 within 180 frames), `0xA0014`, `0xA0015`, `0xA0017..9`, `0xA0001`, `0xA0023`); legless variants `0x6000B..0x60012`; returns whether it was taken | documented |
| `0x00B50A20` | Em0010: hit while held (partner) | 219 |  | when `+0x4C0` bit 0: an attacker with `+0x4C0` bit 0x10 gets the hit-stop and the relay; dying soldiers react by flags | documented |
| `0x00B50E00` | Em0010 vt+0x48: per-frame pre-update | 1619 | Em0010[48] | VR box mode / vanish timers; fade-out `+0xF40`; sight flag `+0x18F0` from the caution word; rays (path in caution 4, obstacle, move area, floor); timers `+0x1088`, `+0x13A8`, `+0x15C8`, `+0xFBC`, `+0x19D0`, `+0x1824`, `+0x19DC`, `+0x1978`, `+0x1B4C`, the armoured stun meter; area link test, Zandatsu targets, held-object release, vanish → `0xB0002`; turn requests, `0x00B3FF10`; the aim target: Raiden (bone 4), a VR object, or in R-00-like stage `0x458` an `explosion` effect object; in notice states the ground objects `0x10800`..`0x10A01` within 5 m; line check between bone 3 and the target (`+0x196C`); ground ray (`Bm0423_GroundCheck`) and wall test; `+0xDD4` bit 4 after 30 frames on a wall; corps message clean-up; `+0x1B18` = on an `0x12040` object | documented |
| `0x00B51680` | Em0010 exec 9: rifle burst from a stop | 481 |  | unit `0x44F`; 30 frames, 3 rounds 6 frames apart on layer 2 (`0x325`) at the target bone; then magazine refill, weapon kind 6, `SetWait` | documented |
| `0x00B51870` | Em0010 exec 0x1000B: jump to a point | 1111 |  | unit `0x446`; flag 10 builds the jump path to `+0x1700` (30 / 3); follows it at 0.04 × dt a frame through `0x447`, up to 2; then `0x448` → `SetWait` | documented |
| `0x00B51FC0` | Em0010: legless think dispatcher | 150 |  | 0x60000 / 0x60001 / 0x60004 / 0x60006 thinks; turns 0x60009 / 0x6000A end within 10° (`0x60000`); falls keep the hit body on | documented |
| `0x00B52090` | Em0010: armless think dispatcher | 178 |  | 0x50000 / 0x50001 / 0x50004 thinks; 0x50006 eases the aim and ends at an empty magazine (`0x50004`, 30 frames) | documented |
| `0x00B52180` | Em0010: aim at the target | 153 |  | in a step with a target and no burst running: `+0x1590` eased 0.1 toward the target pitch × 4/π (±1) | documented |
| `0x00B52220` | Em0010WeaponShield: hit intake | 201 |  | picks the frame's highest-priority hit (not 0x147); a held shield pushes the owner (`0x00A8E5D0`); `0x00B4C3F0` | documented |
| `0x00B522F0` | Em0010 vt+0x334: become a cut piece | 919 | Em0010[334] | base; a piece of a soldier (class `0x01BE9D20`) takes the parent's action, motion and frame, flags, hit points, weapons and hold kind; the armour meshes by flags; the cut's limb flags (`0x00A8CD60`: 4 → `+0xDD4` 0x40000000, 7 → 0x20000000); effect `0x17C`; invincible 10 frames (vt+0x220 `+0x8D8`); reaction by the cut kind (`0x00B4C530`), and the corps told | documented |
| `0x00B52690` | Em0010: create the first weapon | 155 |  | by kind `+0x13DC`: 1 / 7 blade, 2 rifle, 3 RPG, 5 hammer, 6 two blades | documented |
| `0x00B52750` | Em0010: create the second weapon | 134 |  | by kind `+0x13E0`: also 4 shield | documented |
| `0x00B529E0` | Em0010: partner grab chance | 372 |  | not shield / armoured, 1 in 4, `+0x13C8`, no cooldown `+0xFBC`, 1.5..5.5 m and beyond 30°: at least two soldiers within 7 m of Raiden and none already in `0xA0021` / `0xA0022` | documented |
| `0x00B52B60` | Em0010: RPG may fire | 292 |  | Raiden known, not armoured / set flag 0x400000; Raiden's `+0x2664` clear and 1.5 m height difference with sight, or `+0xDD8` 0x8000; no other soldier in `0x1000C` | documented |
| `0x00B52C90` | Em0010: rush chance | 276 |  | not armoured / set flag, `+0x1978` over, `+0x13C8`, 2.5..4.5 m within 45°, rush count `+0xF64` < `+0xF60`, line clear, no other soldier in `0x10008` | documented |
| `0x00B52DB0` | Em0010: target above | 139 |  | with a route flag and Raiden 1.5 m above: area link → `0xC0007`; RPG ready → `0x1000C`; else `0x1E` | documented |
| `0x00B52E40` | Em0010: react-think dispatcher | 483 |  | detaches, then the 0xA00xx / 0xB0002 / 0xC000x react-thinks; flag 0x1A sets hit-stop 2 / 0x78 | documented |
| `0x00B530A0` | Em0010: think dispatcher | 422 |  | thinks for actions 0..0x25, 0xA0000.., 0xA0022 (see `en/em_map.txt`) | documented |
| `0x00B53330` | Em0010: hit entry | 81 |  | `+0xDD4` bit 0x10 while `0x00B4F530` (armoured) or `0x00B4DDD0` runs; a taken hit sets `+0xDB4` bit 0 | documented |
| `0x00B53390` | `Em0010_startup` (vt+0x40) | 6670 | Em0010[40] | object table, scale 1.1 (1.2 shield, 1.3 armoured), body object `Em0140Body` / `Em0010Body` / `Em0142Body` / `Em0144Body` / `Em0150Body` / `Em0152Body` / `Em0160Body` / `Em0170Body`; capsule (0.2 / 3 / 2, 0.9 / 1.2 / 1.1); effect `0x1C2`; voice type 0..4; sitting start (motion 0x14); hit points from parameters 0x2F / 0x30 (0x37 / 0x38, 0x33 / 0x34, 0x3B / 0x3C, 0x3F / 0x40, 0x43 / 0x44) with damage scales 0xA3 / 0xA4 (0xA6 / 0xA7); timers from parameters 0x9F / 0xA0 / 0xB1 / 0xB9 / 0xBA; guard count 0x69 / 0x6A; caution (`0x00C151F0` 8 m), voice capsule 1.9 / 0.5 / 20, `_col.hkx` hit bodies, weapon pick-up, caution table, weapon kinds by `SetType`; weapons created; start routines by `+0x4AC` (1 → 0x100001, 2 → 0x100000, 3 → 0x100002, 4 → 0xE, 5 → 0x1000B, 6 → 0x100003, 7 / 9 → 0x100004, 0xB / 0xC, shield 8 → 0xD0000) and by `+0x4A0` (10 → 0x10000000, 8 box, 0xE → 8, 0xF → 0x70000 shield, 0x10 → 0x30000, 0xC / 0xD); unit sets; armour thresholds 0x80..0x84 / 0x87..0x8B; flags from the set flags | documented |
| `0x00B55410` | Em0010 think 0xF: blade wait | 1088 |  | camera link → `0x19`; group event out of sight → `0x14`; ready blade soldier within 5 m: `0x10002`, partner grab `0xA0021`, close slashes `0x10000` / `0x10001` / `0x10005`; guard weapons: slashes / `0x110001` / rush `0x10008` / grab; far → `0x13`; strafes; `SetWait` within 4 m; beyond 10 m a weapon switch (`0x00B3AD10`) | documented |
| `0x00B585E0` | Em0010: partner aim dispatcher | 71 |  | 0x10000002 → `0x00B52180`, stance walks / turns → their aim helpers | documented |
| `0x00B58670` | Em0010: shield / hammer think | 1045 |  | outside events: ready kind 7: within 3.5 m `0x10014`, within 4 m and level → a random combo `0x10010..0x10013` (not the last one); far → `0x13`; side `0x18` / `0x17` / `0x16`; slashes `0x19..0x1B`; rush; strafes `0x10` / `0x11` / `0x12`; RPG `0x1000C` within 3.2 m height; ninja-run flag after 120 frames; beyond 10 m weapon switch; out of battle: voice timer, camera link, `0x21` when the timer runs out | documented |
| `0x00B58A90` | Em0010: shield strafe think (right) | 703 |  | combos within 3.5 m, slashes / rush, far `0x13`, strafes after 60 frames; at 4 m a combo between 2.5 and 4.5 m; `SetWait` | documented |
| `0x00B58D50` | Em0010: shield strafe think (`0x1A` / `0x1B`) | 732 |  | as above with `0x1B` / `0x1A` side steps | documented |
| `0x00B59030` | Em0010: shield strafe think (2) | 732 |  | the same for the other side (`+0xFB4`) | documented |
| `0x00B59310` | Em0010: shield approach think | 618 |  | combos, `0x13` when far, slashes / rush; `SetWait` beyond 5 m or without a side flag | documented |
| `0x00B59580` | Em0010: shield battle think | 846 |  | not in mode 2: aim tests → `0x120000` / `0x120004` / `0x120001`; wall flag → `0x27` / `0x26`, RPG, strafes; target above (`0x00B52DB0`); combos within 3.5 m, strafes after 30 frames, `SetWait` within 2 m | documented |

### Em0010 (soldiers): weapon-style thinks and the frame (0x00B598D0..0x00B60310)
The battle thinks come in sets per weapon style, each selected by its own think dispatcher: armoured `0x20170` (`0x00B5E570`: slashes `0x10016..0x10019`), two blades (`0x00B5E9C0`: `0x1000D..0x1000F`), shield stance (`0x00B5EDF0`: `0x70008` evade, `0x7000B` pick-up), shield / hammer (`0x00B5E120`, combos `0x10010..0x10013`). Each set has a battle think (action 0xE), strafe thinks (0xF..0x12) and an approach think (0x13).

| Address | Name | Bytes | Owner (vtable slot) | What it does | Status |
|---|---|---|---|---|---|
| `0x00B598D0` | Em0010: armoured battle think | 809 |  | ready within 3.5 m → a random slash `0x10016..0x10019`; far / side turns as the blade think (`0x13`, `0x18` / `0x17` / `0x16`); without sight a side slide `0x10016` or strafes `0x10` / `0x11` / `0x12`; with sight slashes `0x19..0x1B` then `0x10016..`; ninja-run flag after 120 frames; out of battle the voice timer, camera link, `0x21` | documented |
| `0x00B59C00` | Em0010: armoured strafe think | 565 |  | slashes within 3.5 m; `0x13` when far; strafes after 60 frames; at 4 m a slash between 2.5 and 4.5 m; `SetWait` | documented |
| `0x00B59E40` | Em0010: armoured side-step think | 623 |  | slashes; side steps `0x1B` / `0x1A` after 60 frames; `0x13` / `0xF` when far and ready; `SetWait` | documented |
| `0x00B5A0B0` | Em0010: armoured side-step think (2) | 623 |  | the other side | documented |
| `0x00B5A320` | Em0010: armoured approach think | 483 |  | slashes, `0xF` when ready beyond 5 m, `SetWait` beyond 5 m or without the side flag | documented |
| `0x00B5A510` | Em0010: armoured battle think (mode) | 712 |  | aim tests (`0x120000` / `0x120004` / `0x120001`), wall flag → `0x27` / `0x26` / `0x10016`, target above, slashes within 3.5 m, strafes after 30 frames, `SetWait` within 2 m | documented |
| `0x00B5A7E0` | Em0010: two-blade battle think | 1479 |  | camera link → `0x19`; wall flag → strafes `0x12` / `0x10` / `0x11`; out of sight → `0x14`; ready within 4 m: `0x1000E`, within 3.5 m `0x1000F`, within 2 m `0x1000D` (attack timer `+0x18E4`); strafes within 6 m; slashes `0x19..` within 2 m; far `0x13`; side turns; random `0x1000D` / `0x110001` / `0x1000F`, rush, grab `0xA0021`; RPG `0x1000C`; beyond 10 m weapon switch | documented |
| `0x00B5ADB0` | Em0010: two-blade strafe think | 1070 |  | as the blade strafe think with `0x1000D..0x1000F` | documented |
| `0x00B5B1E0` | Em0010: two-blade side-step think | 1013 |  | `0x1000D..F`, side steps `0x1B` / `0x1A`, `0x13`; weapon switch beyond 10 m | documented |
| `0x00B5B5E0` | Em0010: two-blade side-step think (2) | 1013 |  | the other side | documented |
| `0x00B5B9E0` | Em0010: two-blade approach think | 868 |  | `0x1000D..F`, `0x13`, rush; `SetWait` without the side flag; weapon switch | documented |
| `0x00B5BD50` | Em0010: two-blade battle think (mode) | 952 |  | aim tests, wall flag, RPG, strafes, target above, camera link; `0x1000E` / `0x1000F` / `0x1000D` by range | documented |
| `0x00B5C110` | Em0010: shield-stance battle think | 1049 |  | no shield → `0x7000B` pick-up; far `0x13`; `0xF` beyond 5 m; within 5 m one in four `0x10002`; within 2.5 m beyond 60° `0x70008`; side turns, strafes, `0x12` | documented |
| `0x00B5C530` | Em0010: shield-stance strafe think | 486 |  | one in four `0x10002` within 5 m, `0x70008` behind within 2.5 m; far `0x13`; strafes after 60 frames; `SetWait` | documented |
| `0x00B5C720` | Em0010: shield-stance approach think | 213 |  | `0x70008` within 2.5 m beyond 60°; `SetWait` beyond 5 m or without the side flag | documented |
| `0x00B5C800` | Em0010: shield-stance strafe think (2) | 256 |  | one in four `0x10002` within 6 m, `0x70008`; `SetWait` without the side flag `+0xFB0` | documented |
| `0x00B5C900` | Em0010: shield-stance strafe think (3) | 256 |  | the same with `+0xFB4` | documented |
| `0x00B5CA00` | Em0010WeaponShield vt+0x48 | 16 | Em0010WeaponShield[48] | base pre-update, then its hit intake (`0x00B52220`) | documented |
| `0x00B5CA10` | Em0010: rifle think dispatcher | 544 |  | the target's position kept as `+0x16C0` (except 0xC0008); thinks for 0..0x22, 0x20000.. (rifle), 0xC0005..0xC0008, 0xA0020 / 0xB0008 (`0x005F5620` / `0x005F5610`), then the Zandatsu target test (`0x00B34920`) | documented |
| `0x00B5CCC0` | Em0010 vt+0x32C: hit intake | 977 | Em0010[32c] | skips while flagged, invulnerable, without hit bodies, in 0x100000.. actions; under its lock: picks the frame's top hit (not 0x147), clears guard flags, stops effects, the hit side `+0x13CC` (front / back / left / right from the attacker), the hit yaw `+0x914`; shields (`0x00B35B80`) take it, held / partnered soldiers through their own handlers, else `0x00B53330`; motion flag 0x34 or a weapon block gives the attacker a hit-stop instead | documented |
| `0x00B5E120` | Em0010: shield / hammer think dispatcher | 819 |  | thinks 0..0x25 with the 0xE..0x13 set `0x00B58670..0x00B59580`; damage thinks; guard chance; Zandatsu target test each frame | documented |
| `0x00B5E570` | Em0010: armoured think dispatcher | 824 |  | the 0xE..0x13 set `0x00B598D0..0x00B5A510` | documented |
| `0x00B5E9C0` | Em0010: two-blade think dispatcher | 792 |  | the 0xE..0x13 set `0x00B5A7E0..0x00B5BD50`, walk 0x100003 | documented |
| `0x00B5EDF0` | Em0010: shield-stance think dispatcher | 638 |  | 0x70000 returns to the route; the 0xE..0x13 set `0x00B5C110..0x00B4BE30`; 0x7000B → `0x00B390F0` | documented |
| `0x00B5F290` | `Em0010_updateMain` (exec dispatcher) | 3328 |  | runs the action handler of `+0x618` (table in `en/em_map.txt`); then motion flags: 0x1A / 0x1B hit-stop 2 / 0, 5 / 6 guard bits (`+0xDD4` 0x400 / 0x200), 0 turns toward the target (0.2, 0.1°, 5°), 0x26 hit body on, 12 vt+0x318; `0x20160` swaps `face_A` / `Dam_face_A` / `face_C` / `Dam_face_C` by flag 0x38 | documented |
| `0x00B60310` | Em0010 vt+0x4C: per-frame update | 1602 | Em0010[4c] | unless frozen: react-think and weapon carry; frame time `+0x910`; ally in front (`0x00AA9120`, 60°, 4 m) → `+0x13C4`; Raiden behind (> 135°) → `+0x13C8`; `+0x15B4` −1; thrown objects' pick-up; grab-chance counts (`0x00C49730` / `0x00C49880`); voice ground contacts (`hkpAllCdPointCollector`) → `+0x1B68`; think (unless locked) and `Em0010_updateMain`; knock-back velocity `+0x15A0` applied with drag; weapon timers; failed-action voices; the proxy pushed back to the ground when it slid onto a wall | partial |

### Em0030 (Gekko): vtable slots and actions (0x00B60AB0..0x00B632F0)

| Address | Name | Bytes | Owner (vtable slot) | What it does | Status |
|---|---|---|---|---|---|
| `0x00B60AB0` | Em0030 vt+0xFC: pause | 86 | Em0030[fc] | base, `+0xE68` bits 0xA0000000; its two leg hit objects' `+0xBAC` / `+0xBB0` cleared | documented |
| `0x00B60B10` | Em0030 vt+0x100: resume | 96 | Em0030[100] | bits cleared, legs' `+0xBAC` = 1, voice vt+0x108(7) | documented |
| `0x00B60B80` | Em0030 vt+0xC8 | 45 | Em0030[c8] | base, then its voice vt+0xDC | partial |
| `0x00B60BC0` | Em0030 exec 0x10000 / 0x1000A: wait | 244 |  | when `0x00AC46D0`: `+0xE68` 0x20000000; unless `+0xE6C` 0x4000, a leg that may attack sets `+0xBB0` and the corps' 5 s cooldown; unit 5, 120 frames | partial |
| `0x00B60CC0` | Em0030 exec 0x10002 | 238 |  | unit `0x28`, 90 frames, `+0x18D4` = 1; `SetWait`; turning (0.1, 0.1°, 5°) | translated |
| `0x00B60DE0` | Em0030 exec 0x10008 | 286 |  | `+0xE68` 0x20000000; units 8 → 9 until `+0x18D0`; `SetWait` | partial |
| `0x00B60F60` | Em0030: corps cooldown 5 s | 21 |  | `0x00C272A0(5)` | translated |
| `0x00B60F90` | Em0030 exec 0x40004 | 234 |  | unit `0x13` (`0x14` for leg state 4), 90 frames; turning on flag 0 (0.2, 0.1°, 2°) | translated |
| `0x00B61090` | Em0030 exec 0x40005 | 234 |  | unit `0x15` (`0x16`), turning (4°) | translated |
| `0x00B61190` | Em0030 exec 0x40006 | 130 |  | unit `0x4A` → `SetWait` | translated |
| `0x00B61230` | Em0030 exec 0x40007 | 355 |  | hit-stop 1 / 0x78; units `0x1AA` → `0x1AB` (while `+0xE68` bit 0x100) → `0x1AC` → `SetWait` | documented |
| `0x00B613E0` | Em0030 exec 0x30002 | 201 |  | unit by leg state (`0xC3`; 3 `0xC1`, 4 `0xC2`, 6 `0xC4`, mirrored by `+0xE50`), effect 9 (10); `SetWait` | partial |
| `0x00B614C0` | Em0030 exec 0x30003 | 201 |  | unit `0xBE` (`0xBC` / `0xBD` / `0xBF`), effect 9 | partial |
| `0x00B615A0` | Em0030 exec 0x30004 | 361 |  | units `0x45` → `0x46` (×3) → `0x47` → `SetWait` | translated |
| `0x00B61730` | Em0030 vt+0x208: lock point | 36 | Em0030[208] | its position + 1.5 m up | documented |
| `0x00B61760` | Em0030 vt+0x6C: move by | 86 | Em0030[6c] | base; moves the two foot targets `+0xE20` / `+0xE30` by the same step | partial |
| `0x00B617C0` | Em0030 vt+0x70: move to | 77 | Em0030[70] | base; foot targets moved with it | partial |
| `0x00B61880` | Em0030 exec 0x50006 | 156 |  | `+0xDB4` bit 2; unit `0x73`, 90 frames → `SetWait` | partial |
| `0x00B61920` | Em0030: legless think | 168 |  | within 2 m in step 1 and not busy: `+0x93C` = 90, step 2; Raiden's state 1 → step 4; `+0xE68` 0x4000 counts `+0x928` → step 4 | partial |
| `0x00B619D0` | Em0030: think without a target | 47 |  | no target → `SetWait`; past step 1 the hit body on | partial |
| `0x00B61A30` | Em0030 exec 0x5000B: crawl | 399 |  | units `0x81` → `0x82` (×5) → `0x83` (mirrored) → `SetWait` | partial |
| `0x00B61C30` | Em0030 exec 0x70002 | 141 |  | unit `0xAD`, then `SetWait`, `+0xE68` bit 0x2000000 cleared | translated |
| `0x00B61CF0` | Em0030 exec 0x70005 | 141 |  | unit `0xB3`, bit 0x1000000 cleared | documented |
| `0x00B61DA0` | Em0030 exec 0x60002: stunned | 392 |  | hit-stop 4 / 0x78; units `0x112` → `0x113` (×10) → `0x114` → `SetWait` | partial |
| `0x00B61F50` | Em0030 exec 0x60003 | 168 |  | `+0xE68` 0xA0000000; unit `0x170` with the hit body on, then off → `SetWait` | translated |
| `0x00B62010` | Em0030 exec 0x60004 | 255 |  | `+0xE68` 0x40000; units `0x1A6` → `0x1A7` → `SetWait` | translated |
| `0x00B62140` | Em0030: hit body off after a hold | 92 |  | `+0x920` counts down, then its hit body is released | partial |
| `0x00B621D0` | Em0030 exec 0xB0000: death | 306 |  | `+0xE68` 0x20800000; unit by the leg state `+0xDC0` (7 `0xE0`, 9 `0xD1`, 0xB `0xF9`, 0xD `0xEC`, 0xF `0xF2`, mirrored for 8 / 10 / 0xC / 0xE); legs flagged, the corps' 5 s cooldown | partial |
| `0x00B62330` | Em0030 exec 0xB0001 | 331 |  | units `0xDF` / `0xD0` / `0xFB` by `+0xDC0`; turning (0.1, 0.01°, 0.5°); legs flagged | partial |
| `0x00B624E0` | Em0030 exec 0xB0004 | 260 |  | hit-stop 1 / 0x78, then the 0xB0000 death unit | translated |
| `0x00B62610` | Em0030 vt+0x158 | 108 | Em0030[158] | hit kind 0 unless in 0x30001; 0x32 / 0x2D / 0x31 unless in 0xA0002 / 0xA0000 / 0xA0001 | partial |
| `0x00B62680` | Em0030 vt+0x15C | 33 | Em0030[15c] | base, collision class 6; update group 6 (`0x00A93090(6)`: the `+0x604` group, not a collision class); `probes::vt15c` (no live caller of vt+0x15C) | partial |
| `0x00B626B0` | Em0030: place a partner on its motion | 140 |  | unless flag 0x1C: yaw and position from the root motion | partial |
| `0x00B62770` | Em0030: side test for a request | 176 |  | 0x50000 → right side; 0x50002 / 0x50005 → left; 0x5000B by the current action and `+0xDC8` bit 31; 0x30000 / 0x40000 / 0x50001 / 0x50003 / 0x50004 → `+0xDC8` bit 31 | translated |
| `0x00B62870` | Em0030 vt+0x20: hide | 49 | Em0030[20] | base, voice off | partial |
| `0x00B628B0` | Em0030 vt+0x1C: show | 49 | Em0030[1c] | base, voice on | partial |
| `0x00B62900` | Em0030 vt+0x110: set visible | 165 | Em0030[110] | base, its three attachments, `+0xE6C` bit 0x20000 | partial |
| `0x00B629F0` | Em0030: can attack | 31 |  | not Raiden's state 1 and `+0x17FC` clear | translated |
| `0x00B62A10` | Em0030: can attack (2) | 39 |  | also `+0x1810` | partial |
| `0x00B62A40` | Em0030: can attack (3) | 51 |  | Raiden's state 2 → true | partial |
| `0x00B62AD0` | Em0030: angle of Raiden's facing to it | 66 |  |  | translated |
| `0x00B62B20` | Em0030: voice | 34 |  | vt+0x344(3, a, b) | partial |
| `0x00B62B50` | Em0030: not hidden | 25 |  | `+0xE68` bits 0x10000 / 0x4000000 | partial |
| `0x00B62B70` | Em0030: alive and shown | 39 |  |  | translated |
| `0x00B62BA0` | Em0030Wire vt+0x40: startup | 157 | Em0030Wire[40] | base, collision group 2, mode 2, capsule (0.2 / 3 / 2, 0.9 / 1.2 / 1.1), action 0 | partial |
| `0x00B62C40` | Em0030Wire vt+0x44 | 16 | Em0030Wire[44] | base end | replaced |
| `0x00B62C50` | Em0030Wire vt+0x50 | 28 | Em0030Wire[50] | base post-update, vt+0x128 | replaced |
| `0x00B62C70` | Em0030Wire vt+0x14C | 57 | Em0030Wire[14c] | hit kinds 0x32 / 0x33 when linked | partial |
| `0x00B62CB0` | Em0030Wire vt+0x150 | 98 | Em0030Wire[150] | links the attacker; 0x32 → action 2, 0x33 → action 3 | translated |
| `0x00B62E10` | Em0030 vt+0x2D4 | 11 | Em0030[2d4] | hit points ≤ 0 (`0x00AC8A50` false) | replaced |
| `0x00B62E20` | RTTI test `DAT_01BE9D54` | 42 |  |  | replaced |
| `0x00B62EB0` | Em0030 exec 0x10001: alert wait | 665 |  | units 8 → 9 (×10) → 10 → `SetWait`; 600 frames; within (4 + √`DAT_01646208`) m nudges its yaw ±90° | partial |
| `0x00B63170` | Em0030 exec 0x10009: follow a path | 369 |  | path `+0xB24` at 0.05 × dt; unit 9; `SetWait` at its end | partial |
| `0x00B632F0` | Em0030: end when the held item lets go | 113 |  | a holder of class `0x01BE9DB8` whose vt+0x158 accepts → `SetWait` | partial |

### Em0030 (Gekko): actions, request, hit handling (0x00B63370..0x00B6CCE0)
`0x00B66B20` is `Em0030_requestAction` (the request's second argument is the leg state `+0xDC8`; bit 31 = mirrored). The `0x5xxxx` actions are its attacks (`+0x18FC` = attack cooldown `+0x19FC` × 60 at their end), `0x6xxxx` the reactions, `0x7xxxx` the leg-cut / stuck states, `0x8xxxx` death, `0xCxxxx` the jump entrances.

| Address | Name | Bytes | Owner (vtable slot) | What it does | Status |
|---|---|---|---|---|---|
| `0x00B63370` | Em0030 exec 0x30000 | 192 |  | motion blend reset (`0x00A96030`), the sound's state; at the end `SetWait` and the attack cooldown | partial |
| `0x00B63440` | Em0030 vt+0x1B0 | 133 | Em0030[1b0] | held by a `0x01BE9DB8` object: in Raiden's action `0xE4` its count = battle parameter 0x1E; true in `0xE4` / `0xE2` | documented |
| `0x00B634D0` | Em0030 vt+0x2F8: remove | 46 | Em0030[2f8] | voice, `+0x6BC` = 1, removed | replaced (replaced: despawn bookkeeping (voice off, removed flag); the rewrite removes through `TickOut::remove`) |
| `0x00B63890` | Em0030 exec 0x50000: kick | 439 |  | units `0x5A` → `0x5B` (mirrored by `+0xE50`), 90 frames; cooldown; turning slowly (0.03) on flag 0 | partial |
| `0x00B63A60` | Em0030 exec 0x40008 / 0x50001: kick | 435 |  | units `0x63` → `0x64`; cooldown; turning 0.07 | translated |
| `0x00B63C30` | Em0030 exec 0x50002 | 435 |  | units `0x76` → `0x77`; cooldown | partial |
| `0x00B63E00` | Em0030 exec 0x50003: grab kick | 583 |  | units `0x67` → `0x68`; with leg state 0x40000 and flag 10 eases toward Raiden's bone `0xF00` (0.1) and turns | partial |
| `0x00B64060` | Em0030 exec 0x50004: stomp | 807 |  | units `0x67` → `0x6A` (effect `0x15` / `0x17` on flag 0x19) → `0x6B` (a Zandatsu target registered: 3 / 1.5, 0x27, 6, unless set flag 0x200) → `0x6C`; flag 0x31 stops effects; cooldown | partial |
| `0x00B643B0` | Em0030 exec 0x50005 | 439 |  | units `0x6F` → `0x70`; turning with a π offset | partial |
| `0x00B64580` | Em0030 exec 0x50009: combo | 724 |  | units `0x7A` → `0x7B` (repeated; one in five or beyond 5 m ends with `0x7C`) → `0x7D` → `0x7E` → `SetWait` | partial |
| `0x00B64880` | Em0030: hit relay for the wire | 166 |  | a hit from an attacker with `+0x4C0` bit 0x10: hit-stop, invincible 10 frames (vt+0x220 `+0x8D8`), relay | partial |
| `0x00B64930` | Em0030: hit makes it stagger | 90 |  | kind 0x56 with level 10; or alive and not stuck / hidden | translated |
| `0x00B64990` | Em0030: damage a leg | 109 |  | plays the leg's hit layer unit (unless kind 0x54); damage 0 with set flag 2; subtracts from the leg's hit points | translated |
| `0x00B64A00` | Em0030 exec 0x60000: leg flinch | 296 |  | unit by leg (`0x9E` / `0x9F` alternate; leg 3 `0xA0` / `0xA1`; leg 4 `0xA2` / `0xA3`), 120 frames, effect 9; cooldown | translated |
| `0x00B64B30` | Em0030 exec 0x60001: flinch by side | 212 |  | unit `0xA6` (`0xA7` / `0xA9` / `0xA8` by direction), effect 9; cooldown | partial |
| `0x00B64C10` | Em0030 exec 0x80002: fade out | 332 |  | dying; hit body released, effects stopped, corps told, voice; alpha −1/90 a frame on it and its legs, hidden and removed at 0 | partial |
| `0x00B64D60` | Em0030 vt+0x14C: can take a hit kind | 136 | Em0030[14c] | alive: 0x34 / 0x35 always; unless Raiden's state 1: 0x24 / 0x31 when not dying, 0x32 / 0x33 / 0x36 | translated |
| `0x00B66A90` | Em0030: drop the wire | 130 |  | a held `Em0030Wire` (`0x3030A`) released (`0x005FF620`), link and hit body cleared | documented |
| `0x00B66B20` | `Em0030_requestAction` | 476 |  | weapon link released, effects stopped; remembers the previous action / step / leg state; the side test sets bit 31; clears the attack flags, resets the legs' `+0xBB0` / `+0xBAC`; per family: 0x50000 attack flags and the corps cooldown, 0x10000 / 0x40000 / 0x70000 / 0x90000 flags; vt+0x314, the request, leg state `+0xDC8` = argument (mirrored → motion mirror 0x40) | partial |
| `0x00B66D00` | Em0030 vt+0x34C: SetWait | 42 | Em0030[34c] | `0x40000` when stuck-ready (`+0xE68` 0x8000000), else `0x10000` | partial |
| `0x00B66D30` | Em0030 vt+0x350 | 42 | Em0030[350] | `0x40008` / `0x1000A` likewise | translated (`Gekko::set_wait_alt`; no caller in the rewrite) |
| `0x00B66D60` | Em0030: path ray `Em0030UsePath` | 274 |  | 0.5 m above both, filter `0x3FF001B` / 0x10, result `+0x182C` | partial |
| `0x00B671A0` | Em0030: attack line ray `Em0030AttackLine` | 591 |  | reads the last result (blocked by a listed object kind), then casts from 2 m up to Raiden + 1.5 m, radius 0.1 | partial |
| `0x00B673F0` | Em0030: read a ray result | 58 |  | ; the slot's finished-work answer (`0x00907640`, 1 = hit): `probes::CastSlot::hit` | translated |
| `0x00B67430` | Em0030: space ray `Em0030Space` | 313 |  | from 1.5 m up along a local direction, radius 0.2, result `+0x1808`; record: start = position + (0, 1.5, 0), path = offset × rotation `+0x10`, radius 0.2, filter `(group << 16) | 7`, mask `0x3FF001B`, kind 2, slot `+0x1808`: `probes::space_cast` | translated |
| `0x00B67570` | Em0030 vt+0x360: camera targets | 123 | Em0030[360] | itself (or its link), the link 1 and the ally `0x00AC45B0` | replaced (replaced: camera target list (the Gekko, its link and the ally); the follow camera has no such list) |
| `0x00B675F0` | Em0030 vt+0x268: messages | 233 | Em0030[268] | 1 / 2 → caution levels 2 / 4 at the point; 9 / 0xF set `+0xBE8`; 0x15 → its set slot | documented |
| `0x00B67880` | Em0030: Zandatsu target (stun) | 192 |  | alive, not stuck, step > 0, no group event: target 3 / 1.5, 180°, 30°, 0x1003 | partial |
| `0x00B67940` | Em0030 vt+0x13C: can be targeted | 87 | Em0030[13c] |  | documented |
| `0x00B679A0` | Em0030: Zandatsu target (legless) | 235 |  | with `+0xE68` 0x40000: 3.5 / 1.5 (kind 2, 8) in Raiden's state 2, else 4 / 1.5 (0x28, 8) | partial |
| `0x00B67A90` | Em0030: leg armour broken | 700 |  | part 0 (`_EFD01`: hit groups 0, 1, 4..6, effects 400 / `0x193`, a corps message), 1 (`_EFD03`: 7 / 8, `0x191` / `0x194`), 2 (`_EFD02`: 2 / 3, `0x192` / `0x195`); bits `+0xE6C` 0x200000 / 0x80000 / 0x100000 | partial |
| `0x00B67D50` | Em0030: move target | 615 |  | Raiden's position (or the last known `+0x1890`) unless the route says otherwise; within 1.5 m (4 m in 0x40002) `+0x18D0`; the area link; `+0xE68` 0x20000 when it uses the escape point `+0x18E0`; turns toward it | documented |
| `0x00B67FC0` | Em0030: notice timer | 159 |  | as the soldier's (`+0xBD0`) | documented |
| `0x00B68060` | Em0030: can jump | 38 |  | not set flag 0x80, Raiden not in state 1, `+0x17FC` clear | translated |
| `0x00B68090` | Em0030: turn request | 312 |  | with a target and not in reactions / jumps: `0x40007` (or `0xB0004` from `+0xE6A` / `+0xE68` 0x10000); `+0xD44` 0x4000000 | documented |
| `0x00B68250` | Em0030: create the wire | 107 |  | `Em0030Wire` (`0x3030B`) at it | documented |
| `0x00B682C0` | Em0030Wire vt+0x130: hit record | 260 | Em0030Wire[130] | kind 0x16 → a 200 grab hit (level 3, flag 0x2000); kind 0x17 → 0xC9 knock-back (flags 0x20000000 / 0x2000000 / 0x40000, level 7) | translated |
| `0x00B683D0` | Em0030Wire vt+0x1A0: grab | 259 | Em0030Wire[1a0] | a 200 hit reserves kind 0x32 on Raiden and both ends | translated |
| `0x00B684E0` | Em0030 wire hold | 294 |  | units `0x176` → `0x177` on the linked object (`0x00AA4520`) | documented |
| `0x00B68620` | Em0030 wire pull | 607 |  | units `0x17F`, `0x181`, `0x182`, `0x183` on the linked object, the wire length eased each step | documented |
| `0x00B688A0` | Em0030 vt+0x33C: cut kind | 2420 | Em0030[33c] | from the cut's box states: fewer than 3 of boxes 2..26 hit → whole cut (`0x42000`); leg combinations (boxes 2 / 4 / 3 / 5) give leg states 7..0xF, 0x10..0x1B (legless kinds), 3 / 4 / 0x1D (stuck), 0x1C (wire), 0..2 / 5 / 6 by the body flags (`+0xE68` 0x400000 / 0x200000) | partial |
| `0x00B69220` | Em0030 vt+0x338: cut message | 97 | Em0030[338] | when its id is in the list: voice and the `0x20030` message | documented |
| `0x00B69290` | Em0030 vt+0x258: attach a leg | 168 | Em0030[258] | a leg object (class `0x01BE9D70`) into slot `+0xE54` / `+0xE58`, flagged | partial |
| `0x00B69340` | Em0030 vt+0x260: detach a leg | 105 | Em0030[260] |  | partial |
| `0x00B693B0` | Em0030 vt+0x334: become a cut piece | 948 | Em0030[334] | as the soldier's: takes the parent's action, flags and hit points; broken parts by flags; by the cut kind: 0..6 dies (`0x80001`), 7..0xF loses legs (`0x90000`, `0x60005` stuck), 0x10..0x1B legless (`0xB0003`), 0x1D stuck (`0x80004`) | partial |
| `0x00B698E0` | Em0030 vt+0x2A0: found | 31 | Em0030[2a0] | unless hidden / stuck: `0x20000` | translated |
| `0x00B69A70` | Em0030 vt+0x2A4: lost | 195 | Em0030[2a4] | stuck → `0x20001`; walk `0x10008` to the route or the last point | documented |
| `0x00B69B40` | Em0030 vt+0x104: pre-draw | 634 | Em0030[104] | in event 0x46 placed on Raiden's bone `0xF00` (matrix and angles); four sound slots reset; legs' flags cleared | partial |
| `0x00B69DC0` | Em0030 vt+0x108: start | 41 | Em0030[108] | `SetWait` and `0x10000` | translated |
| `0x00B69DF0` | Em0030 vt+0x44: destructor | 346 | Em0030[44] | voice, model, caution member, area link, wire, nine effect slots, rays `+0x17F8..+0x1980`, `0x20030` message | replaced (replaced: destructor (voice, model, effect slots, rays); Rust drops the entity) |
| `0x00B69F50` | Em0030 vt+0x264: placement | 674 | Em0030[264] | the route (`0x10005` with a route), path `0x10009`, route kinds 1 / 2 → jump entrance `0xC0000` / `0xC0001`; set flag 0x20 → start `0x40006`; caution cones from `SetInfo` (`ReflexView*` / `ScoutView*` in degrees); SetInfo record at `+0xAB0`: `+0xAFC` SetRtn, `+0xB08` PathNo, `+0xB0C` WaypointNo (`0x00AA0920`, not ported), `+0xB24` BezierNo, `+0xB84` InitialRtn, `+0xB8C` InitialPos, `+0xB9C` (record `+0xEC`, the reader's owner word); live in `Gekko::place` | partial |
| `0x00B6A200` | Em0030: patrol think | 107 |  | stop done → `0x10005`; group event → `0x20000` | documented |
| `0x00B6A270` | Em0030: notice think | 157 |  | as the soldier's 0xC think (Raiden behind or 12 m: step 4), else route / found | documented |
| `0x00B6A310` | Em0030: idle think | 86 |  | route → `0x10005`, found → `0x20000` | documented |
| `0x00B6A370` | Em0030 exec 0x10003: land | 228 |  | hit body on; unless leg flag 0x20000 the world slow sound stops; unit `0x8F` until landing → `0x10004` | partial |
| `0x00B6A460` | Em0030 exec 0x10004 | 193 |  | unit `0x8E`; at its end ground snap and `0x40000`; cooldown | partial |
| `0x00B6A530` | Em0030: found think | 40 |  | group event → `0x20000` | documented |
| `0x00B6A560` | Em0030 exec 0x10005: patrol walk | 536 |  | unit 9; toward the route point; within 1.5 m → `0x10006`; at a stop → `0x10007` with the next action 0x10005 | partial |
| `0x00B6A780` | Em0030: found think (2) | 40 |  |  | documented |
| `0x00B6A7B0` | Em0030 exec 0x10006: patrol stop | 273 |  | unit 5; then the next route point (`0x10005`) | partial |
| `0x00B6A8D0` | Em0030: alert think | 195 |  | group event → `0x20000`; Raiden's states 7 / 8 / 10 → `0x10007` toward `+0x18E0` with next `0x10008` | documented |
| `0x00B6A9A0` | Em0030 exec 0xC0001: jump in | 1075 |  | units `0xE` / `0x8C` (route kind 2) → on flag 10 the path `+0xB24` at 0.7 × dt → `0xF` / `0x8D` → `0x10` / `0x8E`; at the end the stuck-ready flag and the queued action or `SetWait` | partial |
| `0x00B6ADF0` | Em0030 exec 0x20000: notice | 151 |  | unit `0x2B`, 90 frames → `0x40000`, `+0xE68` 0x8000000 | translated |
| `0x00B6AE90` | Em0030 exec 0x20001: lost | 283 |  | unit `0x4D` → walk `0x10008` to the route / last point | partial |
| `0x00B6AFB0` | Em0030 exec 0x40001: turn | 418 |  | units `0x31` → `0x32` (120 frames) → `0x33` → the queued action | partial |
| `0x00B6B170` | Em0030 exec 0x40002: turn back | 442 |  | units `0x36` → `0x37` → `0x38` / `0x39` (by frame 23) → the queued action | partial |
| `0x00B6B350` | Em0030: leg-state step choice | 348 |  | from leg state 2 / 3 / 4 picks the next step `0x40003` (2 / 3 / 4) by the free legs `+0x1814..+0x181C` | documented |
| `0x00B6B4B0` | Em0030 exec 0x40003: step | 707 |  | unit `0x3C` / `0x3F` / `0x42` by leg state; unless 0x40000 the world slow sound stops; at the end: in leg state 2 with 0x40000 a random attack (`0x50008` / `0x50009` / `0x5000A`) queued after `0x40000`; else a 1-in-5 step, `0x50007` within 15 m or `0x5000A` within 10 m | partial |
| `0x00B6B790` | Em0030 vt+0x19C: hit relay | 179 | Em0030[19c] | as the soldier's | partial |
| `0x00B6B850` | Em0030 vt+0x1A4: message | 624 | Em0030[1a4] | 0xC3: Raiden's grab (kind 0x2D) on it; 0xC4 hit body off; other hits above half life → `0x40003` (0x40002), 0xC1 turns it; else stagger `0x30002` by kind (0xBE / 0xC6 → leg 3, 0xBF / 0xC1 / 0xC7 → 4, 0xC0 / 0xC5 → 4); attack flags by kind (0xBE `0x2000`, 0xC3 `0x4000` 30 frames, 0xC4 / 0xC5 `0x800` and the held item) | partial |
| `0x00B6BB00` | Em0030 vt+0x188: stuck | 127 | Em0030[188] | message 1 → `0x30000` keeping the previous action | documented |
| `0x00B6BB80` | Em0030: combo chance | 215 |  | after step 2 within 8 m at frame 45: `0x50001`, alternating `0x50004` (2 in 3, when it may attack) / `0x50003` | translated |
| `0x00B6BC60` | Em0030 exec 0x5000A: wire throw | 443 |  | creates the wire on Raiden's link (part 2), units `0x173` → `0x174`, then drops it | documented |
| `0x00B6BE30` | Em0030: hit handler | 2420 |  | ignores kinds 0..2 / 0x1B0 / 0x147 / flag 0x10 and jumps; Sam's `0x20600` locks; hit-stop for attackers with bit 0x10; global 0x2000000 → relay; flag 2 breaks armour; in 0x60000 / 0x60001 kinds 0x4B / 0x4C → `0x60003`; leg damage layers `0x9A` / `0x9B`; part armour by hit points; leg broken → `0x60000` (5 / 3 / 4); stun meter `+0x1A08` vs `+0x1A0C` → `0x60004`; flags 0x800 / 1 → `0x60004`, 0x20000 → `0x60002`; staggers by direction `0x60001` (1..4); kind 0x92 strips armour; flag 0x4000 → `0x70007`; stuck → `0x60005` / `0x60006`; damage; kind 0x185 kills; death: corps message 0xE, voice, kill record, `0x80000` / `0x80004` | partial |
| `0x00B6C7B0` | Em0030: cut entry | 472 |  | record `+0x90` 0x20000 strips both legs' armour (`0x00B67A90`, `_EFD03` / `_EFD02`); only with armour off (`+0xE6C` & 0x380000) a cut request (`+0x94`) is taken, when a slow runs (`0x00A8E520`: Raiden `+0x341C` > 0) or the record has `+0x8C` & 0x600 / `+0x90` & 0x40000 / 0x20000, and the cut test `0x00AC8CD0` passes (not needed with 0x20000): `0x00AC8D00`, vtable +0x198(.., 0x100), 1; else 0 → the intake gives it to `0x00B6BE30` (`blade::cut_gate::gekko`; the armour stripping not) | partial |
| `0x00B6C990` | Em0030 exec 0x70000: stuck | 170 |  | unit `0xAC`, effect 9 → `0x70001`, 300 frames | partial |
| `0x00B6CA40` | Em0030 exec 0x70001: stuck hold | 305 |  | `+0xE68` 0x82000000; unit `0xAE` / `0xAF` alternate; a Zandatsu target (3 / 1.5, 10, 1), hit-stop 0 / 7; after 300 frames `0x70002` | partial |
| `0x00B6CB80` | Em0030 exec 0x70003 | 170 |  | unit `0xB2`, effect 9 → `0x70004`, 300 frames | partial |
| `0x00B6CC30` | Em0030 exec 0x70004 | 175 |  | `+0xE68` 0x81000000; unit `0xB4` / `0xB5` alternate; after 300 frames `0x70005` | translated |
| `0x00B6CCE0` | Em0030 exec 0x70006 | 195 |  | unit `0xB8` (`0xB9` for leg state 4), effect 9 → `0x70004`, 300 frames | partial |

### Em0030 (Gekko): deaths, grabs, startup, thinks; Raiden helpers (0x00B6CDB0..0x00B7B440)
`0x00B722B0` is `Em0030_startup` (vt+0x40), `0x00B73E60` its exec dispatcher and `0x00B73B40` its think dispatcher (`en/em_map.txt`). The paired actions `0xA0000..0xA0005` are Raiden's grabs of the Gekko (its kinds 0x2D / 0x31 / 0x32 / 0x34..0x36).

| Address | Name | Bytes | Owner (vtable slot) | What it does | Status |
|---|---|---|---|---|---|
| `0x00B6CDB0` | Em0030 exec 0x70007 | 166 |  | unit `0x1AF`, voice, then `0x80003` | partial |
| `0x00B6CE60` | Em0030 exec 0x90000: legs lost | 285 |  | `+0xE68` 0x26000000; fall unit by leg state (7 `0xDE`, 9 `0xCF`, 0xB `0xF8`, 0xD `0xEB`, 0xF `0xF1`, mirrored for the even ones); then `0xB0000` | partial |
| `0x00B6CFB0` | Em0030 exec 0x80000: death | 737 |  | hit body released, effects stopped; unit `0x102` (`0x103` / `0x104` / `0x105` by the stuck flags), effect 1, `em0030_se_dmg_spark_death`, all armour broken, effect 9, voice; at its end the core explosion (`0x00B67710`), 50 frames, wait for the voice, removed; without a voice fades 1/90 a frame | partial |
| `0x00B6D2B0` | Em0030 exec 0x80001: cut death | 484 |  | unit by cut kind (`0x108`..`0x10A`, 3 `0xEB`, 4 `0xF1`, 5 `0xC7` / `0xCA`, 6 `0xC8` / `0xCB`), effect 9; then as 0x80000 | documented |
| `0x00B6D4C0` | Em0030 exec 0x80003: explode | 203 |  | hit body released, dying, the core explosion, 50 frames, voice end → removed | partial |
| `0x00B6D590` | Em0030: legless think | 118 |  | gives up (`0x80003`) after the notice timer; beyond 5 m (not leg states 0xD..0xF) → `0xB0001` | partial |
| `0x00B6D610` | Em0030: legless crawl think | 125 |  | gives up; within 3.5 m `0xB0002` (leg states 7..0xA) or `0xB0000` | partial |
| `0x00B6D690` | Em0030: legless give-up think | 56 |  |  | documented |
| `0x00B6D6D0` | Em0030 exec 0xB0002: legless attack | 273 |  | unit `0xE1` / `0xD2` (mirrored), then `0xB0000`; legs flagged, the corps' cooldown | partial |
| `0x00B6D800` | Em0030 exec 0x60005: stuck fall | 254 |  | unit by leg state (`0xE2` / `0xD3` / `0xFC` / `0xEE` / `0xF4`), then `0xB0000` | partial |
| `0x00B6D930` | Em0030 exec 0x60006 | 270 |  | hit-stop 4 / 0x78; unit `0xE4` / `0xD5` / `0xFD` / `0xEF` / `0xF5`, then `0xB0000` | partial |
| `0x00B6DA70` | Em0030 exec 0x80004: stuck death | 479 |  | unit `0xE3` / `0xD4` / `0xFA` / `0xED` / `0xF3`, effect 1, spark death sound, effect 9; then the explosion and removal | partial |
| `0x00B6DC90` | Em0030 exec 0xB0003: become legless | 368 |  | maps the cut kinds 0x10..0x1B to leg states 9..0xE with units `0xE6`, `0xE7`, `0xE8`, `0xD7`, `0xD8`, `0xFF` (mirrored for the odd kinds); then `0xB0000` | documented |
| `0x00B6DE30` | Em0030: legless turn end | 31 |  | without `+0xE68` bit 0x100 → `0xB0000` | documented |
| `0x00B6DE50` | Em0030 vt+0x150: start a grab | 399 | Em0030[150] | links the attacker, invincible 10 frames (vt+0x220 `+0x8D8`); kind 0 → `0x30001`, 0x24 → `0x30004`, 0x2D → `0xA0000`, 0x32 → `0xA0002` (the wire to Raiden, action 2), 0x31 → `0xA0001`, 0x34 / 0x35 / 0x36 → `0xA0003` / `0xA0004` / `0xA0005` | partial |
| `0x00B6DFE0` | Em0030 exec 0xA0000: rush block | 741 |  | held by Raiden (class `0x01BE9DB8`), else `SetWait`; unit `0x126`, then the blend "RushBlock" (`0x128` / `0x127`) driven by Raiden's `+0x93C` and frame `+0x938`; `0x129` with the leg Zandatsu target; `0x12A` → `SetWait` | documented |
| `0x00B6E2F0` | Em0030 exec 0xA0001: thrown | 818 |  | placed on Raiden's root motion in his action `0xE3`; unit `0x164`, effect `0xFA` once; flag 0x1F breaks the front armour or kills; `0x166` / `0x167`; dead → kill record and `0x80000` | documented |
| `0x00B6E640` | Em0030 exec 0xA0002: wire tug of war | 1456 |  | unit `0x179` → `0x17B`, a count = battle parameter 0x1E; each frame Raiden's mash (`0x00B7A7C0`, Y prompt `0x00CBC8F0(0x4000)`) subtracts; Raiden wins below 0 (`DAT_018B56B4` = 1, `0x17C`, step 4 on both) else `0x17D` and damages 0x1F / 0x20 / 0x21 on Raiden on flag 11; win: damage 0x22 to it (`0x70005` / `0x80000`), Raiden released (camera 15, `0x00BA6810`); loss: Raiden takes the hits and gets `0xCD` (or `0xDB` without mash) | documented |
| `0x00B6EC10` | Em0030 exec 0xA0003: Zandatsu'd | 811 |  | dying; unit `0x18C` → `0x18D`; flag 0x1F breaks the armour; `0x18E` / `0x18F`; placed on Raiden (`0x00B626B0`); removed when Raiden lets go, else `0x80002` | documented |
| `0x00B6EF70` | Em0030 exec 0xA0004: Zandatsu'd (2) | 788 |  | unit `0x197` → `0x18E` → `0x18F`; armour broken; `0x80002` | documented |
| `0x00B6F2B0` | Em0030 exec 0xA0005: leg rip | 806 |  | unit `0x19D`; the kill record; flags 0x34 / 0x35 / 0x36 break armour parts with a damage tick; `0x19E` → `0x19F` → `0x80003` | documented |
| `0x00B6F5F0` | Em0030: create an attachment | 171 |  | an object by name / id, linked to a bone with a part number, its camera id | partial |
| `0x00B6F6A0` | Em0030: turn toward Raiden | 228 |  | when Raiden is to the side (70..135°) `0x40004` left / right, behind (> 135°) `0x40005` | documented |
| `0x00B6F890` | Em0030: wall ray `Em0030WallCheck` | 280 |  | 2 m forward from 2 m up, radius 0.1, result `+0x1838`; answer of last frame's cast → `+0x183C`, then a 0.1 m sphere from 2 m up along (0, 0, 2) × rotation, record `+4` = 0x1E, kind 0: `probes::WallCheck` (live; readers `0x00B6F6A0` / `0x00B73040` / `0x00B73910` in the port do not read it yet) | translated |
| `0x00B6F9B0` | Em0030: space probes | 659 |  | every 60 frames one of eight `Em0030Space` rays (7 m forward / back / right / left, 2 m diagonals, 10 m up) → free flags `+0x1810..+0x1828`; live through `probes::SpaceProbes` (async casts, frame time `+0x910`) | translated |
| `0x00B6FC90` | Em0030 vt+0x48: per-frame pre-update | 333 | Em0030[48] | timers (`+0x18F0` attack cooldown, `+0xDE8`, the stun meter `+0x1A04`), leg objects updated, the vanish timer, sight from the caution word, the space / path / attack-line / wall rays, the move target, Zandatsu targets, the turn request | partial |
| `0x00B6FDE0` | Em0030 vt+0x32C: hit intake | 641 | Em0030[32c] | three hit slots read; the frame's top hit (not 0x147); hit side flags (`+0xE68` 0x80000..0x400000: front / back / left / right); blocked hits (`0x00B6C7B0`), else the hit handler (or the held one) | documented |
| `0x00B70070` | Em0030: create a leg | 216 |  | the leg object (class `0x01BE9D70`) into slot `+0xE54` / `+0xE58` with hit points from battle parameters 0x36 / 0x37 | partial |
| `0x00B70150` | Em0030: foot contacts | 1827 |  | feet bones `0xE10` / `0xE11` (swapped when mirrored) in the body frame: a foot touches below 0.01 m and lifts above 0.09 m; flags 0x11 / 0x12 force the planted foot, 0x14 or stuck none; a planted foot keeps the body from sliding (root moved by its error); each touch-down at bone 0x62 / 0x42 a ground ray (`em0030_gekko`) and the footstep camera / effect | partial |
| `0x00B70880` | Em0030: jump path | 1287 |  | as the soldier's (`0x00B4D490`) | partial |
| `0x00B70D90` | Em0030Wire vt+0x4C: update | 58 | Em0030Wire[4c] | frame time; action 1 / 2 → wire hold / pull | documented |
| `0x00B70DD0` | Em0030 vt+0x50: post-update | 193 | Em0030[50] | foot contacts; voice follows (`0x008F3CB0` / `0x008F5990`); after 3 frames the cut-piece push (`0x00C45FD0`) with its frame counter `+0xBF4` | documented |
| `0x00B70EA0` | Em0030 exec 0x10007: jump to a point | 985 |  | unit `0xE`; flag 10 builds the jump path to `+0x1960` (30 / 3), follows it 0.04 × dt a frame; `0xF` in the air, `0x10` on landing; then the queued action | documented |
| `0x00B712A0` | Em0030 exec 0xC0000: jump entrance | 1146 |  | as 0x10007 with route kind 2 units `0x8C..0x8E`; then the stuck-ready flag and the queued action | documented |
| `0x00B71740` | Em0030 exec 0x50007: rush | 962 |  | unit `0x86` (90 frames); beyond 60° `0x89`; `0x87` with the attack camera (`0x20030`), the turn limits narrowing 20° a frame from `+0x93C`; repeats while the attack flag 0x4000 holds; `0x88` → cooldown, `SetWait`; flag 0 turns, beyond 100° sets `+0xE68` 0x10000000 for 60 frames | documented |
| `0x00B72120` | Em0030: may attack | 393 |  | the attack-slot gate (`+0xDAE` ≥ 5, slot state 2 / −1), cooldown over, sight; no other Gekko within 100 m attacking (else cooldown + 0.1..1 s) | documented |
| `0x00B722B0` | `Em0030_startup` (vt+0x40) | 3468 | Em0030[40] | object table, `Em0030Body` / `Em0033Body` / `Em0035Body`, hit body, capsule (0.2 / 3 / 2, 0.9 / 1.2 / 1.1), damage scales from parameters 0x29..0x2B (`0x20033` / `0x20035`), hit points 0x14..0x16 (or 0x3E..0x40 with set flag 0x400), stun 0x25 / 0x26, cooldown 0x32, 0x2F / 0x2E; caution table `DAT_018A7CE0` (7 rows) or a fixed view; a sight point at bone 7 1.4 m; caution 30 m; voice 4 / 20; `_col.hkx` with `_BODY` / `_FOOTL` / `_FOOTR`; turn limits for bones 5 / 6 / 0x73 / 0x74; legs `Wp0300`..`Wp030f` by type; the feet's rest points; motion flag map (0x50.. → 0x30..); start `0x40000` for `SetType` 6; effect 0; set flag 0x40 starts hidden | partial |
| `0x00B73040` | Em0030: battle think | 1659 |  | stuck-ready: after `+0x93C` the queued action; group event → `0x20001`; may attack: within 3.5 m a random step `0x40003` (1 in 10) or attacks `0x50008` / `0x50009` / `0x50003` / `0x50004` (by free space), else kick `0x50000` / `0x50005` by angle; within 6 m the same; jump `0x5000A` (6..10 m, 1 in 5), rush `0x50007` (5..30 m), combo `0x50009` / `0x50002`; beyond 15 m `0x50008`; else side steps; turns; `0x40002` when far | partial |
| `0x00B736C0` | Em0030 exec 0x40000: battle wait | 272 |  | far legs flag the corps cooldown; unit `0x2E` (mirrored), 1..2 s | partial |
| `0x00B737E0` | Em0030: turn think | 293 |  | may attack within 5 m: queued kick `0x50000` / `0x50005`; `SetWait` without a target; 0x40002 after the timer; turns; `SetWait` within 3 m | documented |
| `0x00B73910` | Em0030: turn-back think | 553 |  | may attack within 3.5 m: kicks; within 3 m side step `0x40003`; Raiden's states 7 / 8 / 10 → `0x50008`; turns; `SetWait` within 3 m or blocked | partial |
| `0x00B73B40` | Em0030: think dispatcher | 616 |  | thinks per action (see `en/em_map.txt`), then the stun Zandatsu target | partial |
| `0x00B73E60` | Em0030: exec dispatcher | 654 |  | the action handlers; `0x50008`: the jump attack (unit `0x8C` → path toward Raiden 2.5 m short, `0x8D` 6 / 3, collision test `0x00B66FA0`, landing → `0x10004`, else `0x10003`) inline | partial |
| `0x00B741F0` | Em0030 vt+0x4C: per-frame update | 539 | Em0030[4c] | frame time; detach; flags; Raiden in an event → `+0xE6C` 0x4000; think and exec; stuck-ready hit-stop 3 / 0x78; legs' hit bodies on / off; its four look targets aimed at the ally | documented |
| `0x00B74960` | handle release (one argument) | 32 |  |  | documented |
| `0x00B76A90` | handle release (one argument) | 32 |  |  | documented |
| `0x00B76AB0` | object: hit points and value | 27 |  | `0x00A8EE20(a)`, `+0xBF0` = b | documented |
| `0x00B78F70` | event object: set mode 0 | 138 |  | effects stopped; object `0x11013` sends an event camera | documented |
| `0x00B79000` | event object: set mode 1 | 138 |  |  | documented |
| `0x00B79090` | event object: set mode 2 | 138 |  |  | documented |
| `0x00B79180` | Raiden: below the water? | 45 |  | his voice probe's height < 0 | documented |
| `0x00B794F0` | timed slot | 103 |  | counts down a slot's time unless held; clears it at 0 | documented |
| `0x00B79650` | three-way field | 29 |  | `+0xC` / `+0x10` / `+0x14` by the argument | documented |
| `0x00B798A0` | Raiden: timer `+0x3BE4` | 54 |  | counts down by the argument | documented |
| `0x00B79B40` | `StateMachineContext` scalar deleting destructor | 31 | StateMachineContext[4] |  | middleware |
| `0x00B79DA0` | `GetMoneySlotPl0010` destructor | 45 | GetMoneySlotPl0010[0] |  | middleware |
| `0x00B79F30` | Raiden: input word by kind | 171 |  | 5..0x16 → pad words (`+0xE18`, `+0xE20`, …) or fixed masks (8, 1, 0x200, 0x100, 0x8000) | documented |
| `0x00B7A090` | Raiden: input hold timers | 344 |  | three bits of `+0x13E0` latched in `+0x13E4` and cleared after their timers `+0x13E8..+0x13F0` | documented |
| `0x00B7A260` | Raiden: grab frame | 458 |  | a matrix from his partner's frame (`+0x2320`), turned 90° / 180° about X when its up axis tilts beyond 0.4 / 0.7 | partial |
| `0x00B7A490` | Raiden: mash press (A) | 104 |  | outside the event: a press of `+0xCFC` (or 15 held frames of `+0xCF8`) | documented |
| `0x00B7A600` | Raiden: mash press (B) | 130 |  | the same with his pad words `+0x393` / `+0x33E`, 14 frames | documented |
| `0x00B7A710` | 0x18-byte record copy (with handle) | 57 |  |  | documented |
| `0x00B7A760` | Raiden: reset after an event | 61 |  | vt+0x3F0, `+0x2644` = 0, hit body on, gravity 10 | documented |
| `0x00B7A7C0` | Raiden: mash count | 26 |  | presses this frame (`+0xCFC`, `+0x2600`) | partial |
| `0x00B7A840` | Raiden: has 8 (4 in the event) presses | 33 |  | `+0x2844` | documented |
| `0x00B7A8A0` | Raiden: release a grabbed partner | 111 |  | without the partner, or when its vt+0x158 accepts: vt+0x388(0) | documented |
| `0x00B7A920` | Raiden: release a grabbed partner (2) | 111 |  | same | documented |
| `0x00B7A9E0` | Pl0000 vt+0x328 (also Pl1400 / Pl1500 / PlBaseDLC) | 18 | Pl0000[328] Pl1400[328] … | the base update with the frame time | documented |
| `0x00B7AA00` | Raiden: zan display on | 73 |  | unless flag `0x01BEA090` bit 0x8000: `+0x3458` = 1, `DAT_01DC08D4` = 1, `core_se_btl_char_zan`, `0x00DA9230(1)` | documented |
| `0x00B7AA80` | `Pl0000_endSlow` | 161 |  | `core_se_btl_slow_out` when a slow ran; slow timers −1, the zan display off, effects stopped, time groups 0..2 back to 1 | documented |
| `0x00B7AC20` | Raiden: stay on a line | 145 |  | projects his position onto the line `+0xC10` + t·`+0xC20` while `+0xC00` | documented |
| `0x00B7AD00` | Raiden: save the proxy value `+0xF4` | 31 |  |  | documented |
| `0x00B7AD20` | Raiden: restore the proxy value | 23 |  |  | documented |
| `0x00B7AD90` | Pl0000 vt+0x33C | 67 | Pl0000[33c] Pl1400[33c] … | false in vt+0x330, in `0xE8` step > 0, or in `0xE9` | documented |
| `0x00B7B200` | linked object | 42 |  |  | documented |
| `0x00B7B230` | Raiden: camera target point | 34 |  | `0x00C15010` when linked | documented |
| `0x00B7B270` | Raiden: turn toward the lock target | 159 |  | when the target accepts (vt+0x228): its point, vt+0x308 with the arguments | documented |
| `0x00B7B310` | Raiden: active pick-up | 107 |  | `+0x129C` or `+0x12A8` when its item still exists | documented |
| `0x00B7B380` | Raiden: pick-up search | 174 |  | an item near (`0x00C4E710`), else the target's own (vt+0x210) — remembers it in `+0x12A8` / `+0x12AC` (480) and marks it (`0x008A4F80`) | documented |
| `0x00B7B440` | Raiden: damage meshes | 3023 |  | in costume 14 hides `_dam1` / `_dam2` and shows `_dam0` on the body and its parts (hiding `eye_blow`); other costumes by life | documented |

### Raiden (`Pl0000`) helpers in 0x00B7C060..0x00B7FD70
Ported in `player/vitals.rs` (life figures, damage gates, air / ground choices) and `mgrr-formats` `battle_param.rs` (difficulty int / scale); the air choices are pure functions not yet called by the controller (its jump states are not keyed by the exe's action numbers).
The player functions at the end of the enemies' range: small state helpers, the battle-parameter tables, costume mesh switches. Costumes are `DAT_01BEA024` (14 = the prologue's standard body), the difficulty `DAT_01BEA010 & 3`.

| Address | Name | Bytes | Owner (vtable slot) | What it does | Status |
|---|---|---|---|---|---|
| `0x00B7C060` | Raiden: costume 13 armour meshes | 1160 |  | in costume 13 only: shows `saya_arm`, `armor_no`, `back_guard`, hides `armor_dam`, `blood_R` / `blood_W`; argument 1 swaps the blood meshes, 2 shows the damaged armour | documented |
| `0x00B7C530` | Raiden: player flag 0x800 | 29 |  | the player manager (`0x00C13920`) vt+0xAC | translated |
| `0x00B7C550` | Raiden: player flag 0x200 | 29 |  |  | translated |
| `0x00B7C570` | Raiden: player flag 0x400 | 29 |  |  | translated |
| `0x00B7C5B0` | Raiden: use an item point | 367 |  | on the pad press (or `+0x25A8`) when an item point is in reach (`0x009452B0`): consumes it, action `0x2A`, placed at the point's bone `0xF01` frame (vt+0x7C) | partial |
| `0x00B7C730` | Pl0000 vt+0x340: grounded | 24 | Pl0000[340] Pl1400[340] … | its proxy reports ground (`0x008E2740` false) | documented |
| `0x00B7C750` | Pl0000 vt+0x230: lock target | 43 | Pl0000[230] Pl1400[230] … | unless locked out (vt+0x1FC) or in an event: `+0xB80` | documented |
| `0x00B7C780` | Pl0000 vt+0x234: second target | 43 | Pl0000[234] Pl1400[234] … | `+0xB84` | documented |
| `0x00B7C7B0` | Raiden: use a sub-weapon item | 121 |  | item 1 (`0x23A6F56D`, not with the phase test) or 2 (`0x0D92BB0F`): the item's use (vt+0x34); on use effect `199` | documented |
| `0x00B7C830` | Pl0000 vt+0x368: in the cut actions | 36 | Pl0000[368] | actions 0x8A..0x93 except 0x8E | translated |
| `0x00B7C8A0` | Raiden: lose the blade | 88 |  | effects stopped, `+0xAB0` = 1, effect `0xC9` unless `DAT_01BEA064` 0x1000, `+0xB70` = 0 | partial |
| `0x00B7C900` | Raiden: blade state 2 | 54 |  | effects stopped, `+0xAB0` = 2, `+0xB70` = 0 | partial |
| `0x00B7C980` | Raiden: maximum life | 64 |  | `+0x874` + life-up items × `+0x1E40` (none in the prologue, flag `0x01BEA090` bit 31) | translated |
| `0x00B7C9C0` | Raiden: set life | 150 |  | `+0x870` = value, clamped to the maximum | translated |
| `0x00B7CA60` | Raiden: refill life | 87 |  | the player manager's refill, `+0x870` = maximum | partial |
| `0x00B7CB80` | Raiden: life below 10 % | 145 |  |  | translated |
| `0x00B7CC20` | Raiden: life below 30 % | 145 |  |  | translated |
| `0x00B7CDB0` | Pl0000 vt+0x348: can take damage | 51 | Pl0000[348] Pl1400[348] … | not mode 1, `+0x341C` ≤ 0, `+0x3184` ≠ 1 | translated |
| `0x00B7CE20` | Pl0000 vt+0x38C: kill | 50 | Pl0000[38c] PlBaseDLC[38c] | damage 30000, action `0xDA`, hit points 0 | translated |
| `0x00B7CF60` | Raiden: move by a rotated offset | 238 |  | adds a local offset turned by a yaw to the position | documented |
| `0x00B7D050` | handle resolve (discarded) | 11 |  |  | documented |
| `0x00B7D0B0` | handle resolve (discarded) | 11 |  |  | documented |
| `0x00B7D0C0` | linked object | 25 |  |  | documented |
| `0x00B7D560` | Pl0000 vt+0x394 | 73 | Pl0000[394] Pl1500[394] … | outside mode 0: `+0x1078` = 0, layers 1 / 2 faded in 1/60, `+0x2BB4` = 0 | partial |
| `0x00B7D5B0` | Pl0000 vt+0x398: can be interrupted | 63 | Pl0000[398] Pl1400[398] … | false while motion flags 0x3B, 0x3C, 0x40 and 0x41 are all set | translated |
| `0x00B7D710` | Pl0000 vt+0x10C: weapon object | 67 | Pl0000[10c] Pl1400[10c] … | for ids `0x11014` / `0x10106` / `0x11017` / `0x11013` its weapon handle | documented |
| `0x00B7D760` | Pl0000 vt+0x3F4 | 37 | Pl0000[3f4] Pl1400[3f4] … | clears his sound object's `+0x340` / `+0x33C` | translated |
| `0x00B7D840` | Pl0000 vt+0x108: start routine | 90 | Pl0000[108] Pl1400[108] … | proxy off; 1 → vt+0x388(0), `+0xB74` = 0; 2 → `+0xB74` = 1; 3 → vt+0x388(0) | documented |
| `0x00B7D8B0` | Raiden: `+0xB78` unless motion flag 0 | 36 |  |  | translated |
| `0x00B7D9E0` | Pl0000 vt+0x1E8: state machine pause | 24 | Pl0000[1e8] Pl1400[1e8] … | `+0x39E8` = 2, the machine's slot 3 | documented |
| `0x00B7DA00` | Pl0000 vt+0x1EC: state machine resume | 45 | Pl0000[1ec] Pl1400[1ec] … | `+0x39E8` = 0, slot 2 (30, 0, 0) | documented |
| `0x00B7DA60` | Raiden: store a point (mode) | 70 |  | in mode vt+0x32C: `+0x3E40` = 1 and the vec4 at `+0x3E50` | translated |
| `0x00B7DAB0` | Raiden: store a point (2) | 70 |  | `+0x3E24` = 1 and the vec4 at `+0x3E30` | translated |
| `0x00B7DF20` | Raiden: start an event object | 275 |  | the `Et000d` object (`0x4000D`); unless the name is `DAT_0164351C`: slow ended (`+0x341C` = 5, rates 1), `DAT_01DC08D4` = 0; action 0 placed at Raiden with his yaw, its action by name (`0x005CBB20`) | documented |
| `0x00B7E1D0` | Raiden: ground test (1/60) | 21 |  | vt+0x320 | documented |
| `0x00B7E1F0` | Pl0000 vt+0x330: in action 0x47 | 16 | Pl0000[330] |  | translated |
| `0x00B7E200` | Pl0000 vt+0x334: in action 0x7A | 16 | Pl0000[334] Pl1400[334] … |  | translated |
| `0x00B7E410` | Raiden: jump pressed | 35 |  | `+0x41E0` or a fresh press of `+0xE24`, else `+0x5084` | partial |
| `0x00B7E4C0` | Raiden: room effect flag 0x20 | 27 |  | with a room `+0x7CC` (`0x00D82980`) | translated |
| `0x00B7E4F0` | Raiden: airborne | 63 |  | not grounded and no ground within `kNeedHeightFreeFall` (no record `+0x41E0`, or `+0x41E4` ≥ the constant `+0x160`) | partial |
| `0x00B7E530` | Raiden: on the ground | 52 |  | rising below 0.36 m or grounded | partial |
| `0x00B7E570` | Raiden: room effect flag 0x43 | 21 |  |  | translated |
| `0x00B7E5C0` | Pl0000 vt+0x34C | 12 | Pl0000[34c] PlBaseDLC[34c] | flag `0x01BEA090` bit 30 | documented |
| `0x00B7E5D0` | Raiden: action 0x21 when vt+0x34C | 43 |  |  | translated |
| `0x00B7E600` | Raiden: ground test (1/60) (2) | 21 |  |  | documented |
| `0x00B7E640` | Raiden: ground test (1/60) (3) | 21 |  |  | documented |
| `0x00B7E680` | Raiden: ground test (1/60) (4) | 21 |  |  | documented |
| `0x00B7E6C0` | Pl0000 vt+0x160: link a handle | 39 | Pl0000[160] Pl1400[160] … |  | documented |
| `0x00B7E6F0` | Pl0000 vt+0x158: release test | 111 | Pl0000[158] Pl1400[158] … | kind 0 unless in 0x54, 3 unless 0x56, 4 unless 0x57, 9 unless 0x72 before step 4 | documented |
| `0x00B7E760` | linked object | 30 |  |  | documented |
| `0x00B7E7D0` | Raiden: hold an object | 69 |  | `+0x380C` = kind, the handle | documented |
| `0x00B7E820` | Raiden: drop held objects | 46 |  |  | documented |
| `0x00B7E950` | Raiden: ground test with flag 0 | 58 |  | `+0xB78`, vt+0x320 | translated |
| `0x00B7EBA0` | Raiden: pick-up search (2) | 191 |  | as `0x00B7B380`, then the pick-up flags `+0x12A4` / `+0x129C` / `+0xE0C` | documented |
| `0x00B7ED30` | Raiden: battle parameter int by difficulty | 134 |  | `+0x754` int (slot 2) or the difficulty column (slots 0x60 / 0x68 / 0x70 / 0x78) when positive | translated |
| `0x00B7EDD0` | Raiden: battle parameter float by difficulty | 138 |  | slots 0x34 / 0x5C.. | translated |
| `0x00B7EE70` | Raiden: battle parameter scale by difficulty | 141 |  | the difficulty's column, 1 when 0 | translated |
| `0x00B7EF20` | Raiden: damage tables | 1449 |  | reads his attack table from battle parameters 0x10E.. (12 groups × 6, ints / floats × difficulty), 0x11B..0x141, 0x161..0x174, 0x179..0x186, 0x188..0x18A into `+0x142C..+0x1E00` | documented |
| `0x00B7F4E0` | Pl0000 vt+0x3B4: damage scale | 78 | Pl0000[3b4] | (motion flag 0x3B: `+0x27A0`, else 1) × the costume column × the difficulty column | partial |
| `0x00B7F530` | Raiden: player flags read | 22 |  | `0x00C3DAC0` into `+0x53F0` | translated |
| `0x00B7F550` | Raiden: player flag bit | 39 |  | bit n of the `+0x53F0` words | documented |
| `0x00B7F610` | Raiden: player manager vt+0x6C | 14 |  |  | documented |
| `0x00B7F640` | Raiden: run state helper | 162 |  | ground test; vt+0x34C → vt+0x388(0); without the run button (or with global 0x1000000 / 0x800000) action `0x8E` | translated |
| `0x00B7F6F0` | Raiden: run state helper (2) | 162 |  | same | translated |
| `0x00B7F840` | Raiden: wig item id | 182 |  | by the player manager's wig (1..7): `0x4B20F7AE`, `0x20CEB102`, `0x126FFCBB`, `0x70DCE4D0`, `0x3800CB76`, `0x7089ED6C`, `0x6553E9EF` / `0x2250063D` | documented |
| `0x00B7F940` | Raiden: wig unlocked | 59 |  | difficulty 1, or the wig item's vt+0x44 | documented |
| `0x00B7F980` | Raiden: unlock the wig | 53 |  |  | translated |
| `0x00B7FA30` | Raiden: costume 6 poncho | 478 |  | in costume 6 only: the cloth bones' settings and the `poncyo` mesh by the wig | documented |
| `0x00B7FCB0` | Raiden: air dash input | 115 |  | after step 2: jump pressed → action `0x39`; below 300 and falling faster than 8 → `0x3A` | partial |
| `0x00B7FD30` | Raiden: land into 0x38 | 54 |  | on landing (1/30): `+0x8A0` = 1, action `0x38` (2) | partial |
| `0x00B7FD70` | Raiden: fall choice | 84 |  | with the jump button `0x39`; without it, above 400 downward speed `0x38` (4), else nothing | partial |

### Game work: managers and helpers (0x00C20180..0x00C4D770)
`DAT_01BEA100` is the player manager (vt+0x28(0) = Raiden's handle), `DAT_01BE8E54` Raiden's object, `DAT_01BEA108` the `TargetManagerImplement`. Every access to `DAT_01BEA108` goes through `0x00C26530` (create on first use, return the singleton; the only other reader is its destructor `0x00C15770`). Its callers: Raiden's lock-on upkeep `0x00B856E0` (tail: slot C = the lock handle's object unless `DAT_018A9EEC`; on an LT press `0x00B7A490` with B empty, the `0x00B7D160` handle (`+0x11A8`, else the grab partner `+0x1198`) within 5 m of Raiden (vt+0x68 points) → C, then B if still empty; on an LT press with A empty, vt+0x58 `0x00C27130`(Raiden `+0x1188`, yaw `+0x94`, 30°, 5 m) → A; without `0x00B7A500` B and A cleared), the Zangeki root `0x00BD2570` (B; with `+0x34` B, C, A cleared), the entity removal `0x00A806D0` (from `0x00A817F0` / `0x00A819A0`: a removed entity held in A, C or B is let go) and the DLC Zangeki roots `0x0089BFC0` / `0x008D02B0` (vtables `0x01649210` / `0x01649E40`, not in R-00). Only `0x00B856E0` reads slots (A and B as "empty" gates): no camera or HUD code reads the manager; vt+0xC / +0x10 / +0x14 have no caller (the vtable `0x016A352C` is referenced only by `0x00C26530` and `0x00C15740`). `DAT_018A9EEC` = 1 from the RAY startups (`0x00AF6E90`, `Em020a` `0x0054D190`, `0x00815570`), 0 from RAY's armless action `0x00AF6980` (with `0x00C4D1A0(handle, 0)`). Port: `player/target_mgr_wire.rs` on `Combat::target_mgr` (2026-10-20). The enemy manager (`0x00C209F0` / the `+0x3C` list) keeps the shared timers: `0x00C27260` the soldiers' attack cooldown `+0x44`, `0x00C272A0` the Gekkos' `+0x48`.

| Address | Name | Bytes | Owner (vtable slot) | What it does | Status |
|---|---|---|---|---|---|
| `0x00C20180` | Raiden battle parameters: guard table | 259 |  | reads parameters 0x106..0x10B (value, int, float columns) into a record | documented |
| `0x00C20560` | state 2 or 4 | 25 |  | `+4` is 2 or 4 | translated |
| `0x00C21D60` | lock-free stack push | 70 |  |  | middleware |
| `0x00C22330` | 0x30-byte record copy (with handle) | 81 |  |  | documented |
| `0x00C22910` | lock-free stack pop | 155 |  |  | middleware |
| `0x00C232E0` | 0x3C-byte record copy (with handle) | 119 |  |  | documented |
| `0x00C245E0` | sound channel sequence step | 267 |  | two channels (`DAT_01BE9FCC` + 5·n): plays the next entry of the table `DAT_018A99F0` / `DAT_018A9A08` (or `DAT_018A9A38` for negative ids) through `0x00A00A60`, stops the previous ones (`0x00A00BD0`), state machine 0 / 1 / 2 with load tests `0x00C13D30` / `0x00C13D80` | documented |
| `0x00C25110` | target search (enemies and objects) | 752 |  | under the list lock: the nearest-in-angle target within range and angle of a yaw among the enemy list (`+0x44`) and, optionally, the object list (`+0x60`), skipping an exclusion list; each must be targetable (vt+0x200) and alive (`+0x6EC`) | documented |
| `0x00C26000` | count targetable enemies near Raiden | 259 |  | those with `+0x4C0` bit 0x20 within the radius | documented |
| `0x00C26530` | `TargetManagerImplement` create | 77 |  | the singleton `DAT_01BEA108` (0x24 bytes), created on first use and returned | translated |
| `0x00C26580` | TargetManagerImplement vt+0xC: validate | 246 | TargetManagerImplement[c] | clears the three remembered targets (`+0xC` / `+0x1C` / `+0x14`) when they left the entity list | documented |
| `0x00C26680` | TargetManagerImplement vt+0x10: debug list | 209 | TargetManagerImplement[10] | prints `ref` at (400, 85), then every entity's id (prefix + `%04x`) at (400, 100 + 15·n); the print sink `0x00F96550` is empty in retail (`target_debug.rs` `debug_list`) | translated |
| `0x00C26760` | TargetManagerImplement vt+0x14: debug draw | 898 | TargetManagerImplement[14] | marks each target on screen (colours by `+0x690`) and the three remembered targets (sizes 20 / 10 / 15); the circle sink `0x00F95EB0` is empty in retail (`target_debug.rs` `debug_draw`) | translated |
| `0x00C26AF0` | TargetManagerImplement vt+0x18: get target A | 102 | TargetManagerImplement[18] | `+0xC` while it exists | documented |
| `0x00C26B60` | TargetManagerImplement vt+0x1C: set target A | 95 | TargetManagerImplement[1c] | when it is in the entity list | documented |
| `0x00C26BC0` | TargetManagerImplement vt+0x20: get target B | 113 | TargetManagerImplement[20] | `+0x14` | documented |
| `0x00C26C40` | TargetManagerImplement vt+0x24: set target B | 105 | TargetManagerImplement[24] |  | documented |
| `0x00C26CB0` | TargetManagerImplement vt+0x28: get target C | 113 | TargetManagerImplement[28] | `+0x1C` | documented |
| `0x00C26D30` | TargetManagerImplement vt+0x2C: set target C | 105 | TargetManagerImplement[2c] |  | documented |
| `0x00C26DA0` | TargetManagerImplement vt+0x30: entity count | 14 | TargetManagerImplement[30] |  | documented |
| `0x00C26DB0` | TargetManagerImplement vt+0x34: nearest in angle | 390 | TargetManagerImplement[34] | as `0x00C25110` over all entities | documented |
| `0x00C26F40` | TargetManagerImplement vt+0x38 | 116 | TargetManagerImplement[38] | walks the entities calling vt+0x200 (result unused) | documented |
| `0x00C26FC0` | TargetManagerImplement vt+0x3C | 118 | TargetManagerImplement[3c] | the same for targetable enemies | documented |
| `0x00C27040` | TargetManagerImplement vt+0x44: boss lock pitch | 237 | TargetManagerImplement[44] | for a targetable boss in reach: RAY `0x20200` −15°, Gekko `0x20030` −2°, `0x20040` +12° | documented |
| `0x00C27130` | TargetManagerImplement vt+0x58: nearest in angle (positions) | 300 | TargetManagerImplement[58] |  | documented |
| `0x00C27260` | enemy manager: soldiers' attack cooldown | 51 |  | `+0x44` = seconds × 60 (under its lock) | documented |
| `0x00C272A0` | enemy manager: Gekkos' attack cooldown | 51 |  | `+0x48` = seconds × 60 | documented |
| `0x00C272E0` | enemy manager: nearest enemy in a cone | 531 |  | targetable, not dying, distance² within (min, max), the angle to the facing within ± half the cone | documented |
| `0x00C27500` | enemy manager: nearest enemy to an object | 265 |  | within the radius | documented |
| `0x00C27610` | enemy manager: nearest enemy to Raiden | 51 |  |  | documented |
| `0x00C27650` | enemy manager: nearest enemy of an id to a point | 241 |  |  | documented |
| `0x00C27750` | enemy manager: count enemies of an id near a point | 209 |  |  | documented |
| `0x00C27B40` | enemy manager: collect enemies of an id near a point | 193 |  | into a list | documented |
| `0x00C27C10` | enemy manager: collect living soldiers | 146 |  | class `0x01BE9D20` with hit points | documented |
| `0x00C27CB0` | enemy manager: collect enemies near an object | 71 |  |  | documented |
| `0x00C27F40` | enemy manager: set a timed slot | 58 |  | slot n: value and flag (`+0x78 + 8n`) | documented |
| `0x00C28E20` | 0x30-byte record init | 51 |  | handles −1, scale 1 | documented |
| `0x00C2AF30` | eased value from a table | 248 |  | up to eight entries chained by id (`0x00C1AE60`): the last one's target `+0x14` and duration `+0x18` move `+0x3AC` linearly toward it | documented |
| `0x00C2DDC0` | clear `+0x128` under the lock | 52 |  |  | documented |
| `0x00C2DE00` | release a handle under the lock | 53 |  |  | documented |
| `0x00C2DE50` | weak point view ray | 415 |  | a ray `weakPointViewCheck` from 1.35 m above Raiden (his rotated up axis) to the target bone of a weak point; hit point returned (`cut_reach.rs` `ray_hit_to_bone`) | translated |
| `0x00C2DFF0` | weak point view ray (offset) | 725 |  | from 1.35 m above Raiden toward the bone, the hit pushed by a distance along the ray (w lane: bone.w − start.w, start.w uses uninitialised up.w) (`cut_reach.rs` `ray_to_bone`) | translated |
| `0x00C2E2D0` | ray–sphere hit | 437 |  | distance and point where a ray from a point enters a sphere | documented |
| `0x00C311F0` | mark entries with an id | 123 |  | sets bit n for each list entry (kind 0 / 1) containing the id | documented |
| `0x00C31470` | mark entries and flag | 37 |  |  | documented |
| `0x00C3CA80` | any member in battle | 123 |  | a member with caution 4 and `+0x134` bit 0x2000000 (skipping `0x20040` in VR) | documented |
| `0x00C3CCB0` | battle director: battle off | 229 |  | unless in the listed DLC phases (`0xD20`..`0xD75`, `PD30_M2_BTL`): the BGM director vt+0x50; state 2, value 99.99; members told (`0x00A884F0(0)`); `0x009C94E0` | documented |
| `0x00C3CDF0` | battle director: battle on | 127 |  | state 1, 99.99; the HUD's alert (`0x00CBD9F0`); members told (`0x00A885D0` / `0x00A88BE0`); `0x009C9490` | documented |
| `0x00C3D2A0` | battle director: add a member | 92 |  | under the lock, reports a failed insert | documented |
| `0x00C3D300` | object id test | 121 |  | 0 `0x310A1`, 1 `0x31011` / `0x31013`, 2 `0x31013`, 3 `0x31011`, 4 `0x12040` | documented |
| `0x00C3D750` | collectible tally | 177 |  | counts the set bits of one of five flag sets (`DAT_01B77CE0..EC`, `DAT_01B73808`) | documented |
| `0x00C3D870` | collectible reward | 49 |  | when a set reaches its count (9 / 5 / 5 / 5 / 4) calls its reward (table `0x00C3D8F8`) | documented |
| `0x00C3D9D0` | phase flag record lookup | 116 |  | the first armed record (bit 31) whose condition (`0x00D900C0`) holds | documented |
| `0x00C3DAC0` | phase flag words | 122 |  | ORs the four words of every armed record whose condition holds | documented |
| `0x00C3EE70` | `std::string::erase` | 127 |  |  | middleware |
| `0x00C3EF00` | `std::string` grow | 127 |  |  | middleware |
| `0x00C3EFAF` | `std::string` grow (tail) | 94 |  |  | middleware |
| `0x00C3FA00` | quicksort (16-byte records) | 334 |  |  | middleware |
| `0x00C3FB50` | quicksort (12-byte records) | 298 |  |  | middleware |
| `0x00C40800` | record init | 73 |  | handle cleared, id −1 | documented |
| `0x00C414C0` | pick-up available | 38 |  | its owner is alive and `+8` bit 2 clear | documented |
| `0x00C420C0` | request game over | 35 |  | global `0x01BEA060` bit 0x20000000, the reason, `0x00C29A50` | documented |
| `0x00C44940` | weak point plane test | 1924 |  | the Blade Mode plane (at Raiden + 1.35 m, its width / aim) against a weak point's bone: segment and sphere tests (`0x00C1CB90`, `0x00C2E2D0`), the nearest hit returned; `game_mgr::weak_point_plane_test` | translated |
| `0x00C450D0` | plane distance test | 402 |  | a point's distance to the camera plane against a limit (`cut_reach.rs` `within_cut_reach`) | translated |
| `0x00C45FD0` | cut piece push | 1382 |  | for a cut piece's cut faces: the average face normal; for `+0x26C` frames pushes it with (1 − t/T)² × 0.02 × `+0x270` along it, a sideways twist and a pull toward its root. Ported in `cut_piece_push.rs` `cut_piece_push`: only when frame+1 < T and the mean normal (NaN faces skipped, still counted) normalised has y < 0; pushes v=(0.2nx,ny,0.2nz)·s·−0.02·P, v turned π/2 about +Y ·s·0.01·P, (piece−Raiden)·s·0.001·P, then `0x00A17A40`. Unconfirmed: the turn sign of `0x00DDCFE0` (D3DX assumed); w lanes of pushes 1-2 are uninitialised stack (0 here) | translated Batch 13: `0x00DDCFE0` = D3DXQuaternionRotationAxis + D3DXMatrixRotationQuaternion; with the row-vector TransformNormal it is the same turn as glam `from_axis_angle` (settled). |
| `0x00C49590` | list remove (under lock) | 160 |  |  | documented |
| `0x00C49A40` | territory hit loader | ? |  | BXM "PRIM" children: pass 1 sums `0x00D90360` record sizes per "Type" (default 0xFF), allocates ("ナワバリ当たり登録用バッファ…" on failure), pass 2 registers each and reads its shape (`territory.rs` `load_territory`); unconfirmed: descriptor word 0 is uninitialised, `0x00D95780` is a closure | translated Batch 13: descriptor word 0's low bits (stack) are a DEVIATION; `0x00D95780` stays the caller's closure. |
| `0x00C49730` | nearest object of a kind in an angle | 323 |  | kind by `0x00C3D300` | documented |
| `0x00C49880` | count objects of a kind near | 226 |  |  | documented |
| `0x00C49970` | set a collectible | 154 |  | sets bit n of a set; the reward when complete | documented |
| `0x00C4ADD0` | list append (0x70) | 64 |  |  | documented |
| `0x00C4B000` | list erase (0x60) | 265 |  |  | documented |
| `0x00C4B500` | list append (0x90) | 66 |  |  | documented |
| `0x00C4B550` | list erase (0x90) | 355 |  |  | documented |
| `0x00C4B740` | list append (0x30) | 66 |  |  | documented |
| `0x00C4C4E0` | quicksort (0x90 records) | 797 |  |  | middleware |
| `0x00C4D100` | item list: release an owner's items | 160 |  |  | documented |
| `0x00C4D2F0` | item list: clear the marks | 88 |  |  | documented |
| `0x00C4D470` | item list: find by owner | 111 |  |  | documented |
| `0x00C4D5F0` | item list: items in a cone | 371 |  | alive, in range (its radius + the argument), within the angle | documented |
| `0x00C4D770` | item list: items in a cone (list) | 380 |  |  | documented |

### Game work: lock targets, the Zan target list, action points, paths (0x00C4D900..0x00C6AB00)
The lock-target list holds 0x70-byte records (`+8` bit 0 active, bit 2 off, `+0x10` radius, `+0x30` priority, `+0x40` owner); the Zan target list (the enemy info manager's, records of 0x90 bytes, kinds 1 / 2 / 4 / 8 / 0x10 and the marker kinds 0x1000 / 0x2000 / 0x4000, id `+0x8C`) feeds Zandatsu and the weak-point markers; the action points are 0x60-byte records.

| Address | Name | Bytes | Owner (vtable slot) | What it does | Status |
|---|---|---|---|---|---|
| `0x00C4D900` | lock list: distinct owners | 148 |  | up to 16 owners of the records | translated |
| `0x00C4DBF0` | lock list: visible targets | 570 |  | counts records in range whose ray `LockCheck` (filter 0x1E; a capsule test in VR) reaches the owner | translated |
| `0x00C4DF80` | lock list: Xcombo target | 681 |  | the nearest record from Raiden + 0.8 m whose ray `Xcombo` reaches the owner and the owner accepts (vt+0x1F4), else the nearest alive | documented |
| `0x00C4E230` | lock list: dive-kill target | 912 |  | the nearest targetable owner below Raiden within range whose three rays (`isDiveKill AHEAD`, `DOWN`, `HEAD`, 0.5 m) are clear | translated |
| `0x00C4E710` | lock list: nearest record of an owner | 267 |  | to a point, within 500 m | documented |
| `0x00C4E880` | lock list: records of an owner | 104 |  |  | translated |
| `0x00C4E8F0` | lock list: screen target | 844 |  | of an owner's records, those on screen (within the screen box, in front); then the highest priority (plus `+0x3A` when within `+0x3C`) and nearest to the point | translated |
| `0x00C4EC80` | lock list: flagged record | 62 |  | the record with `+0x50`, else `+0x54` | translated |
| `0x00C4EDD0` | action point list: add | 147 |  | under the lock, a 0x60-byte record (`0x005F5800`) | translated |
| `0x00C4F070` | action point list: prune | 128 |  | removes records whose owner is gone | translated |
| `0x00C4FD00` | phase area lookup | 338 |  | the first armed area (bit 0, not id −1) whose shape contains the point (`0x00D900C0` / `0x00D90100` with its object's or bone's frame) | documented |
| `0x00C50000` | collect the entities of 32 slots | 187 |  | through `0x00CA36D0` into the list | partial |
| `0x00C51830` | Zan list: all ids | 130 |  |  | translated |
| `0x00C518C0` | Zan list: copy a record by id | 125 |  |  | translated |
| `0x00C519C0` | Zan list: find a record by id | 103 |  |  | translated |
| `0x00C51A30` | Zan list: has id | 114 |  |  | translated |
| `0x00C51AB0` | Zan list: has an equal record | 126 |  | `0x00C1C890` | translated |
| `0x00C51ED0` | Zan list: plane within reach | 1576 |  | the record's bone frame plus its offset (`+0x10`) against the cut plane (the `+0x20` rotations are computed but never reach the result): true when the plane passes within (size + argument) × 0.01 of the bone (the Zandatsu's 0.1 m test) | translated (`enemy/zan_cut.rs`) |
| `0x00C52690` | Zan list: set state | 107 |  | `+0x38` = state, `+0x3C` = 20 | translated |
| `0x00C52700` | Zan list: set `+0x40` | 102 |  |  | translated |
| `0x00C52770` | Zan list: set `+0x44` | 98 |  |  | translated |
| `0x00C52850` | Zan list: set `+0x48` | 98 |  |  | translated |
| `0x00C529C0` | Zan list: set `+0x50` | 102 |  |  | translated |
| `0x00C52AB0` | Zan list: set `+0x54` | 102 |  |  | translated |
| `0x00C52BB0` | weak point: marker position by enemy | 1605 |  | unless global 0x40: for kinds 2 / 4 / 8 and by the owner's id (DLC ids mapped back): Gekko `0x20030` view ray; `0x20060` two plane tests; `0x20070` / `0x20080` / `0x20100` / `0x20120` / `0x20140` / `0x20150` / `0x20160` / `0x20170` / `0x20220` the plane test (`0x00C44940`) with their offsets / widths | translated (`enemy/zan_marker.rs`) Batch 13: `out` is only written on a hit (the (0,0,0,1) reset is the local vector); the Mastiff `0x20060` tests share one scratch (first lane unwritten stack, taken as 0) and a missed first test counts as (0,0,0) in the tie-break (Raiden's distance from the origin); `MarkerHost::plane_test` runs `weak_point_plane_test` on `plane_frames` (Raiden / bone matrices). |
| `0x00C54720` | free-list push | 70 |  |  | middleware |
| `0x00C54F40` | list insert unique (under lock) | 141 |  |  | translated |
| `0x00C55960` | `std::string::assign` (substring) | 230 |  |  | middleware |
| `0x00C55F20` | intrusive list erase | 103 |  |  | middleware |
| `0x00C567E0` | `cFixedList<tC>::insert` (0x44-byte) | 149 |  |  | middleware |
| `0x00C56880` | `cFixedList<tC>::insert` (0x48-byte) | 157 |  |  | middleware |
| `0x00C56920` | `cFixedList<tC>::insert` (0x20-byte) | 185 |  |  | middleware |
| `0x00C569E0` | `cFixedList<tC>::insert` (handle) | 149 |  |  | middleware |
| `0x00C56A80` | `cFixedList<tC>::insert` (word) | 144 |  |  | middleware |
| `0x00C57120` | enemy list: remove | 176 |  | and from the three special slots `+0x74` | translated |
| `0x00C57F00` | item list: next / previous on screen | 627 |  | the active items in range sorted by screen x; the neighbour of the given one | documented |
| `0x00C59380` | action point list: clear | 17 |  |  | translated |
| `0x00C593A0` | register a Zandatsu target (type A) | 101 |  | a Zan record (`0x00C15420`, angle π) added to the action point list | translated |
| `0x00C59410` | register a Zandatsu target (type B) | 99 |  | with its own angles | translated |
| `0x00C594F0` | action points sorted | 230 |  | by priority (`+0x5C`) into the list | translated |
| `0x00C595E0` | TargetManagerImplement vt+0x50: two nearest | 608 | TargetManagerImplement[50] | the two targetable enemies nearest the camera centre (`0x00DC0F70`, 8 m) except one | documented |
| `0x00C59850` | TargetManagerImplement vt+0x54: three nearest | 632 | TargetManagerImplement[54] |  | documented |
| `0x00C5A1D0` | free-list pop (0x864) | 130 |  |  | middleware |
| `0x00C5A280` | list destructor | 128 |  |  | middleware |
| `0x00C5ABE0` | Zan list: add | 409 |  | unless in the prologue (no Zandatsu marker there, flag `0x01BEA090` bit 31): new id; kinds 2 / 4 lock their owner's caution (`+0xC00`), the slot's link; doubled size when `0x009C5600` | translated Batch 13: the append `0x00C4B500` drops the record when the list (`+0xF4` cap) is full; the id is still returned (`ZanList::target_cap`). |
| `0x00C5AD80` | Zan list: remove | 139 |  |  | translated |
| `0x00C5AF90` | Zan list: ids of a kind | 236 |  | 4 / 8 count as 2 | translated |
| `0x00C5B080` | Zan list: marker update | 2863 | `enemy/zan_marker_update.rs` | copies target `id` (0x00C518C0); gates (record words, owner 0x00A81330/0x00A7C8A0, bone 0x00A12210) and the bone-frame world position (Euler via 0x00DDBAA0/fpatan, Z/Y/X rotation, 0x00DDC1D0 passes) are host-side; needs the player (0x00A7C800); distance to the `DAT_01BEA100` vt+0x28(0) object (decompile drops its y) else to the player; limit = target `+0x44` float if > 0 else `this+0xE8`; when `forced` or within: `+0x50` = cut-reach (0x00C450D0; hit + ref object → 0x00B8C350(dist*1.2)), `+0x48` = 5.0, marker pos (0x00C52BB0), side = camera up x normalised (target-pos) (degenerate: log DAT_0163D0AC, +Y; zero: 0x00DA0730 axis), project pos ± side*size*0.01 (0x00D9FA80), append 0x30 entry (0x00C28E20 init, 0x00C4B740) with screen length. Frame math (batch 13, `frame_pos`): Euler of the bone (x = atan2(m12/|r2|, m22/|r2|), y = asin(−m02/|r2|), z = atan2(m01/|r1|, m00/|r0|)), axes of 0x00DDC1D0(e, 5), pos = T + oz·Z + ox·X + oy·Y; angles of Rx·Ry·Rz·bone to stack `+0x1C0`. Unconfirmed: entry byte layout, gate words | translated |
| `0x00C5BBB0` | Zan list: markers of a kind | 126 |  |  | translated |
| `0x00C5BC40` | Zan list: markers of an owner | 159 |  |  | translated |
| `0x00C5DEF0` | enemy list: add a member | 88 |  |  | translated |
| `0x00C5E220` | enemy list: add (fixed list) | 102 |  |  | translated |
| `0x00C5E700` | phase areas: read | 519 | `phase_area.rs` | under the root `PRIM` node: pass 1 sums the record size (0x00D90360) of each child `Type` byte (0xFF absent); allocates that (0x00DD29B0, no failure check) at `this+0x1C`; pass 2 per child builds a 0x18 record (defaults soFlag 0, soParentPartsNo -1, soDir 0, soId?/soLinkId/soModeNo/soActionNo 0xFF; read by 0x00C13030; +0xC = shape ptr, +0x10 = handle of arg, +0x14 = 1), inserts it into the fixed list 0x01C78C68 (0x00C56920), reads the shape (0x00D95780) and advances. Critical section `this+0x28` when `this+0x40`. Returns 1. Name at 0x016A31D8 only known as `soId...` | translated |
| `0x00C5FB10` | Zan list: Zandatsu hit | 617 |  | for kind 0x10 of an owner: Raiden not mid-event, the plane within reach (`0x00C51ED0`): state 1, the gut record queued, the record removed | translated (`enemy/zan_cut.rs`) |
| `0x00C5FD80` | Zan list: cut through kind 1 | 1010 |  | records whose owner is uncut, object within 2.6 (`0x01646BE0`) of the plane origin and the bone within manager `+0x60` × size of the plane: state 1 and a marker for enemies / `0xF0086` / `0xF0087` / `0xF0089` | translated (`enemy/zan_cut.rs`) |
| `0x00C60300` | effect slot: queue | 243 |  |  | documented |
| `0x00C61BC0` | ray `Xcombo Low Check` | 329 |  | a sphere sweep from Raiden; hits on the given object ignored | translated (`enemy/low_check.rs`) |
| `0x00C62510` | phase areas: load | 98 |  | from an XML binary | documented |
| `0x00C62C50` | effect list: add (world) | 209 |  |  | documented |
| `0x00C62FE0` | effect list: add (bone) | 211 |  |  | documented |
| `0x00C630C0` | effect list: add (bone, offset) | 225 |  |  | documented |
| `0x00C63390` | effect list: add (record) | 214 |  |  | documented |
| `0x00C641C0` | action point: cylinder test | 589 |  | a point within the radius and the height band, facing within the angle; kinds 8 / 10 need the approach within 45°; a `Xcombo Low Check` ray when it requires sight | translated |
| `0x00C64410` | action point: box test | 738 |  | in the point's frame inside the box; kind 8 approach within 45°; sight ray | translated Batch 13: kind 8 fails only when a² > 0.6168503 (equal passes); `param_5` (r_extra) is not used. |
| `0x00C66140` | action points: those in reach | 445 |  | tests each (cylinder / box), sorted | translated Batch 13: `inside` calls `contains_box` itself (no caller closure). |
| `0x00C68660` | path graph: layer | 39 |  | layer n (400-byte stride, 4 = the last) | translated |
| `0x00C68720` | path search: init | 77 |  |  | translated |
| `0x00C68780` | path search: heap push | 92 |  |  | middleware |
| `0x00C687F0` | path search: heap pop | 164 |  |  | middleware |
| `0x00C688A0` | path search: start | 71 |  | 0x500 nodes | translated |
| `0x00C68A70` | path: flag test (from) | 40 |  |  | translated |
| `0x00C68AA0` | path: flag test (to) | 40 |  |  | translated |
| `0x00C68B80` | path: ray result | 81 |  |  | documented |
| `0x00C69C60` | path graph: node by id | 70 |  |  | translated |
| `0x00C6A830` | distance | 43 |  |  | translated |
| `0x00C6A860` | path edge cost | 73 |  | stored cost unless either end is flagged | translated |
| `0x00C6A960` | path: set `+0x88` (under lock) | 54 |  |  | translated |
| `0x00C6A9A0` | path walker init | 190 |  |  | translated |
| `0x00C6AA60` | path walker reset | 85 |  |  | translated |
| `0x00C6AB00` | path walker: distance² to the current node | 58 |  | −1 without one | translated |

### Game work: path finding, sound tables, phase flags, set slots (0x00C6AB70..0x00CAE0A0)
The path graph (`+0x30` nodes of 6 words, mask `+0x118` by layer, node radius `+0x10`) and its A* search (0x500-node heap, 0x30-byte nodes at `+0x8C10`, path length ≤ 4 kept per step) drive the soldiers' and Gekkos' route walks (`0x00C70800` advances, `waypoint1` / `waypoint2` / `ChkNodeSkip` rays). The phase flag sets are bit arrays behind a lock (`0x00C81E40` = set a phase flag).

| Address | Name | Bytes | Owner (vtable slot) | What it does | Status |
|---|---|---|---|---|---|
| `0x00C6AB70` | path walker: planar distance² to the current node | 44 |  | −1 without one | translated |
| `0x00C6B9B0` | path graph: node containing a point | 236 |  | an enabled node of the layer whose radius contains it within 1 m height; else the nearest | translated |
| `0x00C6BAA0` | path graph: node ahead containing a point | 325 |  | as above, only nodes in front of a plane | translated |
| `0x00C6C440` | path search: run | 734 |  | A* from the start node to the goal over links not masked out, cost by edge (×`+0x20` on flagged links), heuristic the straight distance; finishes with the node list, or stops after 4 steps (partial) | translated |
| `0x00C6C720` | path search: request | 301 |  | from a walker's settings (`+0x844..+0x854`) starts the search and marks it done (state 3) | translated |
| `0x00C6C8F0` | path walker: at the last node | 86 |  | the search is done and the index is the last | translated |
| `0x00C6C950` | path walker: start probe | 348 |  | finds the start node and casts `waypoint1` (0.1 m above) to it | partial |
| `0x00C6D930` | path graph: lower bound by id | 85 |  |  | middleware |
| `0x00C6E0B0` | path graph: nodes of a layer | 94 |  |  | translated |
| `0x00C6E510` | path search: immediate | 380 |  | runs a whole search on the stack | translated |
| `0x00C6EAF0` | list erase | 103 |  |  | middleware |
| `0x00C6EC10` | list erase (2) | 103 |  |  | middleware |
| `0x00C6ED60` | `cFixedList<tC>::insert` | 144 |  |  | middleware |
| `0x00C6EDF0` | `cFixedList<tC>::insert` (2) | 144 |  |  | middleware |
| `0x00C6F6E0` | path manager: free search slot | 118 |  |  | translated |
| `0x00C6FCB0` | path graph: node by id (enabled) | 106 |  |  | translated |
| `0x00C70560` | path manager: request a path | 457 |  | takes a free search; without one queues the walker and searches at once; returns the search | translated |
| `0x00C70730` | path walker: set start / goal | 196 |  | releases the old search, requests a new one (0x200 nodes) | translated |
| `0x00C70800` | path walker: next node | 230 |  | advances along the found nodes, the next node and its link; the skip ray released | translated |
| `0x00C70CA0` | path walker: skip probe | 270 |  | a `ChkNodeSkip` ray from the position to the node after next (radius `+0x860`) | partial |
| `0x00C70DB0` | path walker: turn-back skip | 465 |  | the next node is behind (cosine below −0.85) → advance | translated |
| `0x00C70F90` | path walker: off the nodes | 160 |  | not inside the current / previous / next node | translated |
| `0x00C72330` | path manager: run a queued walker | 136 |  |  | translated |
| `0x00C72F00` | path manager: release a search | 262 |  |  | translated |
| `0x00C73010` | path manager: cancel a walker | 163 |  |  | translated |
| `0x00C730C0` | path walker: reset | 150 |  |  | translated |
| `0x00C74490` | path graph: serialize | 1480 |  | archive fields `version` (0x20111216, not checked), `id` (node count), `dataType`, `linkBufferSize`, `append`; nodes, links, `hasParent`, `extendData`, `roomNum` + `room`s. Load reserves count + append nodes (spares id -1) and links + append·8 (spares target -1), files nodes by id unless already there, relinks (`0x00C681D0`) when `+0x90` is set | translated (`enemy/path_archive.rs`) Batch 13: the `+0x40` byte is the map's empty comparator (`0x00C6D850` never reads it); the room count `+0x114` is kept as read (0 or less too) with slot 0 = −1 (`PathHeader::room_num` / `room_slots`). |
| `0x00C73380` | path walker: end probe | 719 |  | the `waypoint2` ray from the goal (0.25 m up); steep hits (normal y < 0.86) drop the node; then starts the search | partial |
| `0x00C76330` | sound table: event of an object (A) | 95 |  | the current table (`DAT_01DBD1A0`) entry's first event when enabled | translated |
| `0x00C76390` | sound table: event of an object (B) | 95 |  | the second event | translated |
| `0x00C763F0` | sound table: bone of an object | 78 |  | (`DAT_01DBD188`), `0xFFFF` when absent | translated |
| `0x00C76440` | collision sound record | 142 |  | fills a sound request from a contact (`0x009EC4B0`) | partial |
| `0x00C76DB0` | collision sound: play by object | 105 |  |  | partial |
| `0x00C76E20` | contact list: first body | 62 |  |  | translated |
| `0x00C76E60` | record init (13 words) | 49 |  |  | translated |
| `0x00C76EA0` | matrix record init | 84 |  | identity | translated |
| `0x00C76F00` | record clear (12 words) | 42 |  |  | translated |
| `0x00C76F30` | contact: owner, material, bone | 108 |  |  | partial |
| `0x00C76FA0` | contact: first body of a shape | 31 |  |  | partial |
| `0x00C76FC0` | collision sound: post at a contact | 113 |  | the sound system's position helpers and the event | partial |
| `0x00C77040` | collision sound: post (2) | 114 |  |  | partial |
| `0x00C770C0` | collision sound: object A | 237 |  | the table's bone and event (`0x00E5E130`) | partial |
| `0x00C771B0` | collision sound: object B | 241 |  | (`0x00E5E170`) | partial |
| `0x00C81B30` | flag set: set bit | 71 |  | under the lock | translated |
| `0x00C81C60` | flag set: test bit | 38 |  |  | translated |
| `0x00C81DD0` | flag set: test bit (2) | 38 |  |  | translated |
| `0x00C81E40` | phase flag: set | 71 |  |  | translated |
| `0x00C81FB0` | flag set: load | 129 |  | reads up to 10 words from the save block (`0x009C44E0(1)`) | partial |
| `0x00C82240` | flag set: set bit (3) | 71 |  |  | translated |
| `0x00C82550` | flag set: set bit (4) | 71 |  |  | translated |
| `0x00C826D0` | flag set: restore | 124 |  | copies four saved words (`DAT_01B77DE4..`) back when the set has fewer than 10 | translated |
| `0x00C82950` | flag set: set bit (5) | 71 |  |  | translated |
| `0x00C82AD0` | flag set: restore (2) | 124 |  | from `DAT_01B77DF4..` | translated |
| `0x00C9DA40` | route cursor init | 31 |  |  | translated |
| `0x00C9DA70` | route cursor: next | 49 |  | wraps; backwards when reversed | translated |
| `0x00C9DB20` | route cursor: point flag | 63 |  | bit n of the point's word `+0xC` | translated |
| `0x00C9DB60` | route cursor: arrival flag | 119 |  | bit n of the previous point's `+0xE` | translated |
| `0x00C9E380` | set slot: entity | 37 |  | the slot's entity when used (16 slots of 0x660) | translated |
| `0x00C9E690` | set slots: living count | 71 |  |  | translated |
| `0x00C9E8B0` | set slot: member handle | 46 |  |  | partial |
| `0x00C9EA70` | set slot: handle when active | 52 |  |  | partial |
| `0x00C9EAB0` | set slot: clear a member | 76 |  |  | partial |
| `0x00C9EB80` | set slot: extra record | 34 |  |  | translated |
| `0x00C9EFC0` | set slot: member value | 62 |  |  | translated |
| `0x00C9F000` | set slot: mark a member | 81 |  |  | translated |
| `0x00CA01F0` | route: point position | 235 |  | in the route's object / bone frame unless flagged world | partial |
| `0x00CA02E0` | route: nearest point | 134 |  |  | translated |
| `0x00CA03B0` | route cursor: position | 60 |  |  | translated |
| `0x00CA12C0` | set slots: member by id | 106 |  |  | partial |
| `0x00CA3140` | route: closest point on the route | 687 |  | the nearest point and its neighbours, the projection (`0x00D909F0`), the cursor moved forward or back | translated |
| `0x00CA36D0` | set slots: all members | 162 |  |  | partial |
| `0x00CAC330` | set: done state 5 | 35 |  |  | partial |
| `0x00CAC9D0` | any pad input | 82 |  | any key of the table `DAT_018B5D80`, mouse buttons or the two flags | partial |
| `0x00CAD030` | menu row map | 69 |  | 0 → 0, 2..6 → 3..7, else 1 | translated |
| `0x00CAD390` | HUD may show | 67 |  | not in the prologue's event / pause state | partial |
| `0x00CAD4B0` | screen x scale | 20 |  | width / 1280 | partial |
| `0x00CAD4D0` | screen y scale | 20 |  | height / 720 | partial |
| `0x00CAD4F0` | mouse x in layout space | 105 |  | from the cursor, windowed or full screen | partial |
| `0x00CAD560` | mouse y in layout space | 106 |  |  | partial |
| `0x00CAE000` | UI part: start closing (A) | 48 |  | states 1 / 2 → 3 | translated |
| `0x00CAE0A0` | UI part: start closing (B) | 48 |  |  | translated |

### UI / HUD: prim work, cUICtrl, UI hit areas, HUD layout (0x00CAE180..0x00D20C90)
The UI draws through `cUIPrimWork` (quads of 4 vertices / 6 indices, draw modes 0..9 choosing the shader set, blend by `+0x70`), the `cUICtrl` node trees (colour × the global UI colour, nodes under alpha 1/255 skipped) and the HUD layout slot table (`0x00CE0370`, one slot set per mode; the prologue picks sets 3 / 4). Pointer input goes through the UI hit lists (`cUIHitData`, collision records added / found by id).

| Address | Name | Bytes | Owner (vtable slot) | What it does | Status |
|---|---|---|---|---|---|
| `0x00CAE180` | UI part: may show | 272 |  | from the global UI flags | documented |
| `0x00CAEEC0` | set three fields | 24 |  |  | documented |
| `0x00CAEF00` | UI prim buffer: allocate | 129 |  |  | documented |
| `0x00CAEFD0` | UI prim buffer: allocate (2) | 140 |  |  | documented |
| `0x00CAF060` | UI quad build | 1102 |  | 4 vertices and 6 indices from a rect, the UV rotated by modes 1..4 | documented |
| `0x00CB2250` | button icon index by pad type | 180 |  | maps a button to its icon for the current pad type | documented |
| `0x00CB3870` | ContentCheck vt+0x10 | 11 | ContentCheckFrameBase[10] ContentCheckWindowBase[10] … |  | translated |
| `0x00CB3890` | LostDevice frame vt+0x8 | 66 | ContentCheckFrameBase[8] ContentCheckWindowBase[8] … |  | translated |
| `0x00CB3C20` | free two buffers | 71 |  |  | documented |
| `0x00CB5F10` | set dirty flag | 12 |  |  | translated |
| `0x00CB6470` | set dirty flag (2) | 12 |  |  | translated |
| `0x00CB68B0` | set dirty flags | 132 |  |  | translated |
| `0x00CB6D30` | set dirty flags (2) | 69 |  |  | translated |
| `0x00CB74A0` | object id is RAY or a 0x405xx boss part | 94 |  | ids 0x20200..0x20203, 0x2020x, 0x21020 or 0x40500..0x40502 | documented |
| `0x00CB7A40` | HUD record table: clear | 25 |  | up to 6 records at `DAT_01DC4290` | documented |
| `0x00CB7A60` | HUD record table: add | 76 |  |  | documented |
| `0x00CB7AE0` | HUD value: set | 161 |  | change counter bumped when it differs | documented |
| `0x00CB8BF0` | HUD value: set (2) | 109 |  |  | documented |
| `0x00CBAC80` | 16-slot accumulator | 152 |  |  | documented |
| `0x00CBB410` | 20-slot request table: add | 108 |  |  | documented |
| `0x00CBC8F0` | QTE button prompt: show | 202 |  | the prompt record (`DAT_01DC1274`) with the button mask (`DAT_018B56B0`) | documented |
| `0x00CBC9C0` | QTE button prompt: hide | 155 |  |  | documented |
| `0x00CBD9F0` | alert display: reset | 31 |  |  | documented |
| `0x00CC1250` | message queue: push | 78 |  | 9 slots | documented |
| `0x00CC5800` | allocate n records of 0x28 | 123 |  |  | documented |
| `0x00CC6430` | clamp RGBA to 0..1 | 149 |  |  | documented |
| `0x00CC7640` | cUICtrl: release | 249 |  |  | replaced |
| `0x00CC8370` | binary search of 0x40-byte records | 102 |  |  | middleware |
| `0x00CC9000` | load a UI id file | 201 |  | `%s%04x.uid` by the package table `0x018B3A30` | partial |
| `0x00CC90D0` | input mode detection | 262 |  | pad or mouse: a stick past 600 or a key switches to pad, mouse motion to mouse; repeat counters 10 / 13 | translated |
| `0x00CCA770` | cUIWork destructor | 31 | cUIWork[0] |  | replaced |
| `0x00CCA790` | UI colour × the global colours | 238 |  |  | documented |
| `0x00CCAA70` | cUIPrimWorkBase constructor | 235 |  |  | documented |
| `0x00CCAB70` | cUIPrimWorkBase destructor | 53 | cUIPrimWorkBase[0] |  | replaced |
| `0x00CCABB0` | cUIPrimWork: set matrix and mode | 81 |  |  | documented |
| `0x00CCACA0` | UI draw mode 0: base shader setup | 305 |  |  | partial |
| `0x00CCADE0` | UI draw mode 1: shader setup | 274 |  |  | partial |
| `0x00CCAF10` | UI draw mode 2: shader setup | 274 |  |  | partial |
| `0x00CCB030` | UI draw mode 3: shader setup | 274 |  |  | partial |
| `0x00CCB150` | UI draw mode 4: shader setup | 273 |  |  | partial |
| `0x00CCB270` | UI draw mode 5: custom object shader setup | 414 |  |  | partial |
| `0x00CCB410` | UI draw mode 6: lit shader setup | 427 |  |  | partial |
| `0x00CCB5C0` | UI draw mode 7: shader setup | 317 |  |  | partial |
| `0x00CCB700` | UI draw mode 8: shader setup | 317 |  |  | partial |
| `0x00CCB840` | UI draw mode 9: grid texture setup | 568 |  | textures `0x484B51B5` / `0x3F4C6123` | partial |
| `0x00CCBA80` | cUIPrimWork: draw | 1411 | cUIPrimWorkBase[4] cUIPrimWorkFan[4] … | blend mode by `+0x70`, the render targets, the mode's shader setup, then the quads | partial |
| `0x00CCDDA0` | layout: play a state | 79 |  |  | translated |
| `0x00CCE830` | ContentCheck vt+0xC: draw | 219 | ContentCheckFrameBase[c] ContentCheckWindowBase[c] … |  | documented |
| `0x00CD0060` | UI work init | 62 |  |  | documented |
| `0x00CD2A30` | cEffectDatsuDisp destructor | 71 | cEffectDatsuDisp[0] |  | replaced |
| `0x00CD4530` | object register (32 slots) | 242 |  | objects of id 0x31013 | partial |
| `0x00CD4630` | object unregister (32 slots) | 105 |  |  | translated |
| `0x00CDE410` | cCustomObjCtrlManager destructor | 63 | cEffectDatsuDispParts[0] |  | documented |
| `0x00CDEEC0` | play states on the nodes | 91 |  |  | documented |
| `0x00CE0370` | HUD layout slot table per mode | 3773 |  | fills the slot set for a HUD mode (positions, parts); in the prologue sets 3 / 4 | documented |
| `0x00CE12E0` | HUD layout: mode 0xE | 10 |  | calls `0x00CE0370` with 0xE | documented |
| `0x00CE4290` | UI draw list ordering | 238 |  | 28 layers | translated |
| `0x00CE4C10` | cCustomObjCtrlManager destructor (2) | 63 | cCustomObjCtrlManager[0] |  | documented |
| `0x00CE4C50` | UI part vt+4: state machine | 139 | ContentCheckFrame[4] ContentCheckWindow[4] … | open / shown / closing / closed | translated |
| `0x00CEAA00` | UI hit data: release | 94 |  |  | documented |
| `0x00CEAA60` | UI hit data: release (2) | 67 |  |  | documented |
| `0x00CECDA0` | cEffectDatsuDispParts vt+8 | 33 | cEffectDatsuDispParts[8] |  | documented |
| `0x00CECDD0` | cEffectDatsuDispParts vt+0x14 | 122 | cEffectDatsuDispParts[14] | after 5 frames shows / hides its states | documented |
| `0x00CF5A90` | list append (12-byte) | 74 |  |  | middleware |
| `0x00CF6AF0` | cUICtrl destructor | 36 | cUICtrl[0] |  | replaced |
| `0x00CF6B20` | cUICtrl: draw the nodes | 1717 | cCustomObjCtrl[4] cUICtrl[4] | node colours × the parent's, nodes under alpha 1/255 skipped, the mask modes | documented |
| `0x00CF72D0` | mouse delta clamp | 177 |  | to 0.05 when `DAT_01BEA084` bit 0x800 | documented |
| `0x00CFD090` | UI hit: lookup | 162 |  |  | documented |
| `0x00CFD440` | cUIHitData constructor | 35 |  |  | documented |
| `0x00CFD4B0` | UI collision list: add | 243 |  |  | documented |
| `0x00CFD730` | UI collision list: find | 139 |  |  | documented |
| `0x00CFD830` | UI collision list: find (2) | 73 |  |  | documented |
| `0x00CFD880` | UI collision list: add (2) | 338 |  |  | documented |
| `0x00D0B8E0` | destructor | 65 | cEffectDatsuDispBase[0] |  | replaced |
| `0x00D120A0` | destructor (2) | 65 | cCustomObjWorkBase[0] |  | replaced |
| `0x00D120F0` | UI hit area: register | 148 |  |  | documented |
| `0x00D12710` | UI cursor hit record | 429 |  | the cursor against the areas, the hit recorded | translated |
| `0x00D12E40` | cUIHitData destructor | 77 | UICollision::cUIHitData[0] |  | documented |
| `0x00D1E000` | UI hit nodes: register | 156 |  | nodes of type 9 | translated |
| `0x00D20C90` | UI hit list: process | 86 |  |  | translated |

### UI hit list, phase helpers, the attack collision objects (0x00D20CF0..0x00D7DF40)
`Collision` (vtable `Collision::vftable`, 0x110 header in front of the shape) is the attack / hit volume object: shapes `CollisionSphere` (radius `+0x510`), `CollisionCapsule` (ends `+0x540` / `+0x550`, radius `+0x590`, length `+0x594`), `CollisionBox` (sizes `+0x510..`), `CollisionCylinder` (`+0x530` / `+0x540`, radius `+0x570`), `CollisionImpactWave` (a growing sphere), `CollisionMesh`. Each frame `detectionForPenetration` casts its shape through Havok with the filter `layer << 16 | 0x1C` (both the current pose and, when `+0x38C` = 1, the sweep from the previous pose); contacts become history records (5 kept, `lib::StaticArray<Collision::History,5>`; one hit per body per frame `Collision::WithinOneFrame`).

| Address | Name | Bytes | Owner (vtable slot) | What it does | Status |
|---|---|---|---|---|---|
| `0x00D20CF0` | UI hit list: process when enabled | 23 |  | `DAT_01DC0730` set → `0x00D20C90` | translated |
| `0x00D23540` | cEffectDatsuDispBase vt+0x14: load | 125 | cEffectDatsuDispBase[14] | layout `hud0060` (`0x00CC9000(2, 0x60)`), state 4, hit nodes registered | translated |
| `0x00D450C0` | pa10 phase step: RAY's hint voice | 108 |  | on sub-phase 0x118 outside menu modes 2..4 posts `R00h1000_121010` on Raiden | partial |
| `0x00D45A70` | phase: sub-phase is a named one | 30 |  | `+0x38` equals the crc of the name | documented |
| `0x00D46690` | load `_EnemyWay%02x.bxm` | 91 |  | the n-th enemy route file of the phase | documented |
| `0x00D466F0` | phase is in group 0xC00 / 0xD00 | 31 |  |  | documented |
| `0x00D46710` | phase is a Sam / DLC phase | 65 |  | ids 0xE21..0xE50, 0xC71..0xC75 or 0xC00..0xCF0 | documented |
| `0x00D46780` | phase is in group 0xC00 | 21 |  |  | documented |
| `0x00D467A0` | phase is in group 0xD00 | 21 |  |  | documented |
| `0x00D4EF90` | sub-phase index by name | 73 |  | in the phase's sub-phase table (`+0x118`, records of 0x2C, crc at `+0x20`); −1 | documented |
| `0x00D4F0B0` | sub-phase order: is before | 111 |  | compares the current sub-phase's index with a named one's; unknown names logged | documented |
| `0x00D4F120` | sub-phase is before (by name) | 34 |  |  | documented |
| `0x00D72670` | CollisionUserData destructor | 31 | CollisionUserData[4] |  | replaced |
| `0x00D73030` | CollisionAttackData constructor | 31 |  |  | translated |
| `0x00D73060` | CollisionAttackData destructor | 31 | CollisionAttackData[4] |  | replaced |
| `0x00D73100` | CollisionAttackDataProxy destructor | 31 | CollisionAttackDataProxy[4] |  | replaced |
| `0x00D73120` | CollisionAttackDataProxy: new (shared data) | 67 |  |  | translated |
| `0x00D73BD0` | CollisionAttackDataProxy: new (own copy) | 79 |  |  | translated |
| `0x00D771D0` | Collision: set `+0x390` | 13 |  |  | documented |
| `0x00D77210` | Collision: release the sound handle | 64 |  | `+0x428` / `+0x42C` | documented |
| `0x00D77250` | Collision: set owner id pair | 23 |  | `+0x410` / `+0x414` | documented |
| `0x00D77270` | Collision: owner differs | 30 |  |  | documented |
| `0x00D773D0` | CollisionCapsule: bounding radius | 34 | CollisionCapsule[1c] | max(length / 2, radius) | documented |
| `0x00D77410` | CollisionSphere: debug draw | 137 | CollisionSphere[14] | colours by hit state | documented |
| `0x00D774A0` | CollisionBox: bounding radius | 90 | CollisionBox[1c] | the largest half size | documented |
| `0x00D77500` | CollisionBox: debug draw | 53 | CollisionBox[14] |  | documented |
| `0x00D77540` | CollisionCylinder: bounding radius | 34 | CollisionCylinder[1c] |  | documented |
| `0x00D77580` | CollisionImpactWave: set radii and speed | 39 |  | start, end, growth; current = start | documented |
| `0x00D775B0` | CollisionImpactWave: debug draw | 53 | CollisionImpactWave[14] |  | documented |
| `0x00D776E0` | CollisionMesh: debug draw | 53 | CollisionMesh[14] |  | documented |
| `0x00D77C50` | Collision: set hit kind | 50 |  | `+0x3F0..+0x3F8`, frame stamp from Raiden's `+0x4B4` | documented |
| `0x00D77C90` | Collision: set the offset vector | 42 |  | `+0x400` | documented |
| `0x00D77CC0` | Collision: set the owner frame's position | 36 |  |  | documented |
| `0x00D77D20` | Collision: direction from the owner to a point | 279 | CollisionBox[18] CollisionCapsule[18] … | normalised; up when zero | documented |
| `0x00D77E40` | Collision: take a sound handle | 127 |  |  | documented |
| `0x00D77EC0` | Collision: history record n | 40 |  | when not consumed | documented |
| `0x00D77FD0` | Collision: unconsumed history count | 67 |  |  | documented |
| `0x00D78120` | Collision: physics body release | 94 |  |  | documented |
| `0x00D78380` | CollisionCapsule::detectionForPenetration | 260 | CollisionCapsule[10] | the capsule cast at the pose, then the sweep from the previous one | documented |
| `0x00D78490` | CollisionCapsule: debug draw | 486 | CollisionCapsule[14] |  | documented |
| `0x00D78680` | CollisionSphere: update the centre | 49 | CollisionSphere[24] | from the owner frame | documented |
| `0x00D786C0` | CollisionSphere::detectionForPenetration | 194 | CollisionSphere[10] |  | documented |
| `0x00D78790` | CollisionBox: update the centre | 49 | CollisionBox[24] |  | documented |
| `0x00D787D0` | CollisionBox::detectionForPenetration | 262 | CollisionBox[10] | half sizes, the sweep as a 0.1 m capsule | documented |
| `0x00D788E0` | CollisionCylinder::detectionForPenetration | 555 | CollisionCylinder[10] |  | documented |
| `0x00D78B10` | CollisionCylinder: debug draw | 486 | CollisionCylinder[14] |  | documented |
| `0x00D78D00` | CollisionImpactWave::detectionForPenetration | 66 | CollisionImpactWave[10] | sphere at the current radius | documented |
| `0x00D78DA0` | CollisionMesh::detectionForPenetration | 163 | CollisionMesh[10] | the mesh shape with the filter swapped in, 0.01 tolerance | documented |
| `0x00D78E50` | Collision: enter rigid body | 51 |  | the body's name copied to `+0x394` | documented |
| `0x00D78E90` | Collision: leave rigid body | 40 |  | name `leaveRigidBody` | documented |
| `0x00D790A0` | history record copy | 143 |  |  | documented |
| `0x00D79810` | history record constructor | 179 |  | ids, flags, position, normal, contact, depth | documented |
| `0x00D79F30` | Collision: add a hit | 528 |  | marks hit (`+0x41C`), skips a body already in the history, the depth from the shape (vt+0x1C), pushes a record (5 at most) | documented |
| `0x00D7A140` | Collision: create the phantom body | 595 |  | the shape at the owner frame in the physics world with its filter, flags from `+0x48` | documented |
| `0x00D7A3A0` | Collision body constructor | 88 |  | created at once when the owner is live | documented |
| `0x00D7A5C0` | CollisionImpactWave: grow | 181 | CollisionImpactWave[24] | radius += speed × time scale, clamped to start..end | documented |
| `0x00D7ACC0` | Collision: stop | 79 |  | releases the contact listener; hit state off | documented |
| `0x00D7AD10` | Collision: build its body | 76 | CollisionBox[20] CollisionCapsule[20] … |  | documented |
| `0x00D7AD60` | Collision: contact callback | 786 | CollisionBox[c] CollisionCapsule[c] … | contacts whose body name matches the entered one become hits (`0x00D79F30`) | documented |
| `0x00D7B0F0` | Collision: release a reference | 135 |  | the last one frees the body | documented |
| `0x00D7B650` | history record copy (2) | 143 |  |  | documented |
| `0x00D7B890` | Collision: start | 77 |  | a contact listener, hit state on | documented |
| `0x00D7C050` | Collision constructor | 579 |  | the collectors, history (5) and within-one-frame (5) arrays | documented |
| `0x00D7C2B0` | Collision destructor | 260 |  |  | replaced |
| `0x00D7CFC0` | RTTI name `Collision` | 52 | Collision[4] |  | middleware |
| `0x00D7D060` | RTTI name `CollisionCapsule` | 52 | CollisionCapsule[4] |  | middleware |
| `0x00D7D0C0` | CollisionCapsule destructor | 49 | CollisionCapsule[8] |  | replaced |
| `0x00D7D150` | RTTI name `CollisionSphere` | 52 | CollisionSphere[4] |  | middleware |
| `0x00D7D1B0` | CollisionSphere destructor | 49 | CollisionSphere[8] |  | replaced |
| `0x00D7D240` | RTTI name `CollisionBox` | 52 | CollisionBox[4] |  | middleware |
| `0x00D7D2A0` | CollisionBox destructor | 49 | CollisionBox[8] |  | replaced |
| `0x00D7D340` | RTTI name `CollisionCylinder` | 52 | CollisionCylinder[4] |  | middleware |
| `0x00D7D3A0` | CollisionCylinder destructor | 49 | CollisionCylinder[8] |  | replaced |
| `0x00D7D430` | RTTI name `CollisionImpactWave` | 52 | CollisionImpactWave[4] |  | middleware |
| `0x00D7D490` | CollisionImpactWave destructor | 49 | CollisionImpactWave[8] |  | replaced |
| `0x00D7D610` | RTTI name `CollisionMesh` | 52 | CollisionMesh[4] |  | middleware |
| `0x00D7D670` | CollisionMesh destructor | 49 | CollisionMesh[8] |  | replaced |
| `0x00D7D950` | Collision destructor (deleting) | 30 | Collision[8] |  | replaced |
| `0x00D7DEF0` | CollisionCylinder: new | 77 |  | 0x580 bytes | documented |
| `0x00D7DF40` | CollisionBox: new | 77 |  | 0x560 bytes | documented |

### Collision factories, effect areas, state machine nodes, parkour probes, physics jobs, area shapes (0x00D7DF90..0x00D908F0)
The parkour checker (`+0xD58` its constants, `+0xD60` the origin, `+0xD70` up, `+0xD80` forward, `+0xD90` side axes: Raiden's local Y / Z / X, `0x00A926E0` / `0x00A925A0` / `0x00A92640`, filled by `0x00B95B30`; `+0xDA4` the proxy radius, `+0xDA8` the keep distance, `+0xDAC` half the radius) casts rays tagged with their purpose (`avoid`, `diveroll`, `sliding`, `forceLongCliff`) against the surfaces' attribute bits (`0x800` avoid, `0x2000000` wall avoid, `0x40000` dive roll, `0x20000` sliding, `0x800000` long cliff) and fills the player's parkour request slots (`+0x3F4`, `+0x624`, `+0x694`, …). Area shapes (the trigger / effect / phase areas) are records whose first byte is the kind: 0 sphere, 1 cylinder (top / bottom), 2 prism of four points, 3 polyline with radius, 4 capsule-like cylinder in a matrix, 5 / 6 / 7 boxes and oriented shapes, 8 none; they read their fields by name from BXM (`Trans`, `RoomOffset`, `PreCheckRadiusSqr`, `Radius`, `Point0..3`, `HeightHalf`, `WorldMatrixIm0..3`, `Quat_x..w`).

| Address | Name | Bytes | Owner (vtable slot) | What it does | Status |
|---|---|---|---|---|---|
| `0x00D7DF90` | CollisionSphere: new | 77 |  | 0x530 bytes | documented |
| `0x00D7DFE0` | CollisionImpactWave: new | 77 |  | 0x540 bytes | documented |
| `0x00D7E080` | CollisionMesh: new | 77 |  | 0x520 bytes | documented |
| `0x00D81E90` | effect area: switch on / off | 157 |  | the area id of a room's area list (`0x3024`), slot n (< 64): bit 0x8000000 marks it scripted, bits 0xA0000000 on or off, under the lock (R-00's areas 10 / 20 switched by the phase scripts) | documented |
| `0x00D821A0` | StateMachineContext constructor | 23 |  |  | documented |
| `0x00D821D0` | state machine node: contains id | 64 |  | recursive over the two children | documented |
| `0x00D82210` | StateMachineNode vt+8: reset | 16 | StateMachineNode[8] |  | documented |
| `0x00D82220` | StateMachineNode vt+0xC: enter | 64 | StateMachineNode[c] | children first, state 2 once | documented |
| `0x00D82260` | StateMachineNode vt+0x10: execute | 64 | StateMachineNode[10] | children; state 3, time += the context's frame time | documented |
| `0x00D822A0` | StateMachineNode vt+0x14 | 55 | StateMachineNode[14] | state 4 | documented |
| `0x00D822E0` | StateMachineNode vt+0x18 | 55 | StateMachineNode[18] | state 5 | documented |
| `0x00D82320` | StateMachineNode vt+0x1C | 55 | AnyDiveRollStatePl0010[1c] AnyHighOverJumpStatePl0010[1c] … | state 6 (shared by the parkour states' nodes) | documented |
| `0x00D82360` | StateMachineNode vt+0x20: exit | 55 | StateMachineNode[20] | children in reverse; state 7 | documented |
| `0x00D823A0` | StateMachineNode vt+0x24: leave | 52 | StateMachineNode[24] |  | documented |
| `0x00D82410` | state machine node: resolve the next node | 186 |  | a node with a next id is replaced by the factory's node (the old one exited and freed); children resolved recursively | documented |
| `0x00D82530` | StateMachineNode constructor | 50 |  |  | documented |
| `0x00D825D0` | state machine: enter a node once | 78 |  |  | documented |
| `0x00D82650` | free a pointer | 26 |  |  | middleware |
| `0x00D82720` | state machine node: append a child at the end of the chain | 58 |  | entered once | documented |
| `0x00D82760` | state machine node: destroy | 127 |  | children first, exit, state 8 | documented |
| `0x00D827E0` | state machine: any node has id | 89 |  |  | documented |
| `0x00D82980` | state machine: has id | 16 |  |  | documented |
| `0x00D82990` | state machine: enter + execute all | 73 |  |  | documented |
| `0x00D829E0` | state machine: vt+0x14 on all | 52 |  |  | documented |
| `0x00D82A20` | state machine: vt+0x18 on all | 52 |  |  | documented |
| `0x00D82BF0` | state machine node: add a child | 72 |  |  | documented |
| `0x00D82C40` | state machine: resolve all nodes | 190 |  | replaced nodes removed from the list | documented |
| `0x00D82D10` | state machine: destroy all | 196 |  |  | documented |
| `0x00D82F40` | state machine: node list alloc | 117 |  | 32 nodes (`lib::StaticArray<StateMachineNode*,32>`) | documented |
| `0x00D82FF0` | Raiden's parkour constants: defaults | 598 |  | e.g. ground thickness 0.098, wall 0.1, sliding / dive roll turn 2° (0.0349 rad), cliff distances 1.5..6 m, heights 2.01 / 3.01 (the values the BXM may override) | documented |
| `0x00D83250` | jump: launch speed and angle for a height and distance | 56 |  | v = √(2·g·h)/g·g …; returns the length and `atan2` angle | documented |
| `0x00D83290` | jump: launch angle for a range | 166 |  | from 60° down by 1° until the landing distance falls in [d, d + 1]; else 45° | documented |
| `0x00D83540` | parkour probe: up × length | 54 |  | `+0xD70` | documented |
| `0x00D83580` | parkour probe: forward × length | 54 |  | `+0xD80` | documented |
| `0x00D835F0` | parkour record: set the flag | 20 |  | records of 0x70 | documented |
| `0x00D83610` | parkour records: clear | 133 |  |  | documented |
| `0x00D836D0` | parkour flags serialise | 145 |  | `dashGearSingle`, `wallRunFromJumpOnly` | documented |
| `0x00D83770` | parkour constants serialise | 5909 |  | `kThresholdBase`, ground / wall thickness, special landing height, front / up lengths, sliding / dive roll turn and distance, horizontal bar, cliff distances / heights (short / middle / long) and the rest of the block | documented |
| `0x00D85060` | serialise the flags block (one type id) | 112 |  |  | documented |
| `0x00D850D0` | parkour flag set constructor | 143 |  | reads `freeRunFlag` | documented |
| `0x00D85790` | parkour probe: avoid | 586 |  | ray `kFrontMaxLenght` ahead from half radius + 1 m up; an `0x800` body with nothing between (`kThresholdBase` short) sets record 9 `+0x20`; within `kMaxDistanceOfHighObstacle` horizontal also `+0x4` valid, `+0x8` dist, `+0xC` height 3.0 | translated |
| `0x00D859E0` | parkour probe: wall avoid | 401 |  | ray 1 m down from 0.2 m up; an `0x2000000` body underfoot sets record 9 `+0x20`, `+0x4`, dist 3.0, height 3.0 and `+0x2C` (the avoid flag `0x00B8B610` reads with record 12 to jump straight to kind 5) | translated |
| `0x00D85B80` | parkour probe: dive roll | 649 |  | a ray from half the radius + 1 m up `kFrontMaxLenght` forward; a body with `FlagValue` `0x40000` and nothing between marks record 15 seen (`+0x6B0`); within `kDistanceOfDiveRoll` horizontally (and under the limit `+0xE10` when set) it requests the dive roll (`+0x694`, distance `+0x698`) | documented |
| `0x00D85E10` | parkour probe: sliding | 1475 |  | room (`+0x10`): no hit at half the radius up within radius + 1 m + keep ahead, nor behind (each falling back to a diagonal down to the keep height at the feet); then a ray at half the radius up `kFrontMaxLenght` forward: a `FlagValue` `0x20000` body with nothing between marks record 14 seen (`+0x640`), within `kDistanceOfSliding` it requests the slide (`+0x624`, distance `+0x628`) | documented |
| `0x00D87970` | parkour probe: forced long cliff | 556 |  | an `0x800000` surface within 1 m requests the long cliff jump (6.0 / 2.0); `player/freerun.rs` `force_long_cliff` | translated |
| `0x00D89A90` | listener list: notify all (0) | 87 |  | under the lock | documented |
| `0x00D89AF0` | listener list: notify all (value) | 100 |  |  | documented |
| `0x00D89E60` | listener manager: notify (0) | 34 |  |  | documented |
| `0x00D89E90` | listener manager: notify (value) | 39 |  |  | documented |
| `0x00D89EC0` | listener manager: add | 87 |  |  | documented |
| `0x00D89F90` | listener list: remove | 159 |  |  | documented |
| `0x00D8A1D0` | listener manager: remove | 35 |  |  | documented |
| `0x00D8AC30` | lock-free stack push | 70 |  |  | middleware |
| `0x00D8B020` | lock-free stack pop | 158 |  |  | middleware |
| `0x00D8B330` | physics job slot: release (0x130) | 102 |  |  | documented |
| `0x00D8B460` | physics job counters: add | 56 |  | Raiden's (`0x2xxxx` objects) and all | documented |
| `0x00D8B4A0` | physics job counters: remove | 56 |  |  | documented |
| `0x00D8B4E0` | physics job: may start | 185 |  | enough free heap (> 1 MB in four pools) and the per-kind limit; with `DAT_01BEA090` bit 0x100000 never | documented |
| `0x00D8B880` | cut job: plane record | 648 |  | origin, normal and up normalised, the angle range clamped to 0..2π, the plane basis and its inverse | documented |
| `0x00D8BC00` | physics job slot: release (0x210) | 132 |  | reference counted | documented |
| `0x00D8C550` | cut job: request a mesh cut | 190 |  | when allowed and the model is ready: the plane record and the job (`0x00A1C430`); else notifies the owner (vt+0x1C8) | documented |
| `0x00D8CBF0` | job queue: push a 0x3C-word record | 168 |  | lock-free | documented |
| `0x00D8D620` | point to box: squared distance | 147 |  |  | documented |
| `0x00D8D6C0` | point inside box | 95 |  |  | documented |
| `0x00D8D720` | sphere touches box | 47 |  |  | documented |
| `0x00D8D9F0` | area shape: read the common fields | 232 |  | kind bytes, `PreCheckRadiusSqr`, `oldTrans`, `Trans`, `RoomOffset` | documented |
| `0x00D8DAE0` | area sphere: read | 62 |  | `Radius` | documented |
| `0x00D8DB20` | area cylinder: read | 134 |  | `Radius`, top, `Bottom` | documented |
| `0x00D8DBC0` | area prism: read | 296 |  | `Point0..3`, top, `Bottom`; edge vectors precomputed | documented |
| `0x00D8DCF0` | area polyline: read | 173 |  | `Radius`, `PointNum`, `PointList` | documented |
| `0x00D8DDA0` | area oriented cylinder: read | 248 |  | `Radius`, `HeightHalf`, `WorldMatrixIm0..3` | documented |
| `0x00D8DEA0` | area oriented prism: read | 362 |  | `Point0..3`, `HeightHalf`, matrix | documented |
| `0x00D8FB20` | area prism: contains a point | 163 |  | inside the height band and the four edges | documented |
| `0x00D90100` | area shape: contains a point | 1212 |  | by kind in the shape's (object / bone) frame: sphere, cylinder band + radius, prism edges, polyline distance below the radius, oriented cylinder, kinds 6 / 7 by their helpers (`0x00D9C6C0` / `0x00D95C60`), 8 never | documented |
| `0x00D90360` | area shape: record size by kind | 66 |  | 0x60 / 0x80 / 0x460 / 0xA0 / 0xC0 / 0x150 / 400 / 0xF0 | documented |
| `0x00D903D0` | area shape: fix up after load | 115 |  | cylinder band around `Trans`; kind 5's matrix re-based | documented |
| `0x00D904A0` | area shape: read the rotation | 218 |  | position and `Quat_x..w` | documented |
| `0x00D90580` | area box (sides): read | 221 |  | left / right / front / back extents (`RIGHT`, `FLONG`, `BEHIND`, …) | documented |
| `0x00D90660` | area rotated cylinder: read | 104 |  | `Radius`, height | documented |
| `0x00D908F0` | point to oriented box: squared distance | 246 |  |  | documented |

### Geometry helpers for the area shapes (0x00D909F0..0x00D9FAB0)
Plain vector maths used by the area shapes and the cut jobs (closest points, separating-axis tests, planes). Kind 8 is the eight-point hull read from `Point0..7`; kind 7 a six-plane hull tested by `0x00D95C60`.

| Address | Name | Bytes | Owner (vtable slot) | What it does | Status |
|---|---|---|---|---|---|
| `0x00D909F0` | closest point on a segment | 161 |  | parameter clamped to 0..1 | translated |
| `0x00D90BF0` | closest point on a triangle | 1129 |  | the vertex / edge / face regions | translated |
| `0x00D91800` | segment against box overlap | 456 |  | separating axes of a segment (centre / half vector) and a box (corners), epsilon 1e-6 | translated |
| `0x00D91D90` | sphere touches oriented box | 42 |  | the squared distance `0x00D908F0` against r² | documented |
| `0x00D91DC0` | oriented box against plane | 168 |  | which side and whether it straddles | documented |
| `0x00D93A30` | plane record init | 42 |  | normal (0, 1, 0), d 0 | translated |
| `0x00D93A90` | plane from a point and a normal | 83 |  | d = n·p and the squared length of n | translated |
| `0x00D93B70` | project a point onto a plane | 83 |  |  | translated |
| `0x00D93BD0` | eight-point hull: face normals | 657 |  | cross products of the edges of the bottom and top quads | translated |
| `0x00D93E70` | area hull (kind 8): read | 327 |  | `Point0..7`, then the normals | translated |
| `0x00D95490` | area sphere: contains a point (world) | 64 |  |  | translated |
| `0x00D954D0` | area sphere: contains a point (in a frame) | 98 |  |  | translated |
| `0x00D95780` | area shape: read by kind | 200 |  | 0 sphere … 8 hull | translated |
| `0x00D95AC0` | point on the inner side of a triangle's plane | 402 |  |  | translated |
| `0x00D95C60` | area box (kind 7): contains a point | 225 |  | six face tests | translated |
| `0x00D95F80` | triangle normal | 263 |  | normalised; up when degenerate | translated |
| `0x00D96A00` | sphere against sphere | 72 |  |  | translated |
| `0x00D99510` | plane from three points | 88 |  |  | translated |
| `0x00D9FA80` | apply `0x00DE5B60` to the work at `+0xB0` (scale −1) | 35 |  | wrapper | translated |
| `0x00D9FAB0` | apply `0x00DE4DC0` to the work at `+0xB0` | 25 |  | wrapper | translated |

### Game system 1: casts, Raiden's state choosers, Zandatsu checks, record tables (0x00600000..0x008D90B0)
Many of these are small members of Raiden's state classes (`Pl0010` states, owner at `+0x5E0`): they pick the next action through `0x00A8CAF0` (request action id) from the pad masks (`+0xCFC` / `+0xCF8` pressed against the bindings `+0xE18..+0xE3C`) and the buffered presses (`+0x2568`, `+0x256C`, `+0x25B4..`). Action ids: `0x1000xx` the ground moves / attacks, `0x200xx` the light / strong starts, `0x800xx` sub-weapon, `0x90000` / `0xE0000` / `0x100xx` the air / jump table. The checked cast `ptr & -(rtti_is(ptr, T) != 0)` appears as "cast to …".

| Address | Name | Bytes | Owner (vtable slot) | What it does | Status |
|---|---|---|---|---|---|
| `0x00600000` | RAY roof: fire the 7 pod bullets |  |  | for 7 slots: a `0x3B005` bullet (kind 6, 30 / 150 frames, 0xA00) from each slot's frame at 0.1..800 m toward Raiden (`0x00AD3BE0`) | documented |
| `0x00601C30` | set the aim point `+0x1220` |  |  |  | documented |
| `0x00602820` | object: create its impact wave |  |  | a `CollisionImpactWave` (layer 2) at radius 0.4 with the object's attack data, started | documented |
| `0x00602CB0` | create an `impactWave` object (0x3F000) |  |  | with its `CollisionImpactWave` at `+0x870` | documented |
| `0x00602DC0` | impactWave object: destroy |  |  | releases the collision | documented |
| `0x00606DE0` | cast to the class of `DAT_01BE9EF4` |  |  |  | documented |
| `0x00606E40` | cast to the class of `DAT_01B35300` |  |  |  | documented |
| `0x0065F570` | cast to the class of `DAT_01BE9C20` |  |  |  | documented |
| `0x00708E60` | flag block defaults |  |  | ten words, mostly 1 | documented |
| `0x00808650` | motion work: init at `+0x98` |  |  |  | documented |
| `0x00808850` | RTTI type of `SignalContext` |  |  |  | middleware |
| `0x00808870` | SignalContext destructor |  |  |  | documented |
| `0x0085BF90` | handle → object (when valid) |  |  |  | documented |
| `0x0085C1B0` | handle → object (unused result) |  |  |  | documented |
| `0x0085C270` | Zandatsu prompt in |  |  | `DAT_01DC08BC` = 1, sound `core_se_btl_char_datsu_in` | documented |
| `0x0085C300` | arm a 300-frame timer once |  |  | calls vt+0x3E0(0xB5) the first time | documented |
| `0x0085C430` | get `+0x3E60` |  |  |  | documented |
| `0x0085C460` | get `+0x3E70` |  |  |  | documented |
| `0x0085C530` | both `+0x5430` and `+0x542C` set |  |  |  | documented |
| `0x0085C5B0` | StateMachineFactory destructor |  |  |  | documented |
| `0x0085C5F0` | RTTI type (`DAT_01DC53C4`) |  |  |  | middleware |
| `0x0085C630` | StateMachineNode destructor |  |  |  | documented |
| `0x0085C910` | Raiden: sub-weapon / item use choice |  |  | unless `DAT_01BEA090` bit 0x40000: an item in hand → 0x100043; else by the sub-weapon kind (`0x00B7F610`): 1..4 / 7 → 0x10003A, 5 / 6 → 0x100040 | documented |
| `0x0085D910` | Raiden: light-attack press → 0x10000F |  |  | the binding or buffered press; resets the string counter past 3 | documented |
| `0x0085DCF0` | Raiden: start a paired motion `0x11405` |  |  | on the held target; `+0xB9C` = 4 | documented |
| `0x0085DEF0` | matrix work reset |  |  | identity | documented |
| `0x008609B0` | pointer array: allocate n |  |  | 0x20-aligned; logs on failure | documented |
| `0x00860A80` | cast to the class of `DAT_01BE9C3C` |  |  |  | documented |
| `0x00860B50` | cast to the class of `DAT_01B35260` |  |  |  | documented |
| `0x00860B80` | cast to the soldier class (`DAT_01BE9CA8`) |  |  |  | documented |
| `0x00860C00` | copy a vector when the target is set |  |  |  | documented |
| `0x00860DE0` | thread access counter: enter |  |  | per-thread count; the first one calls `0x00DD72C0` | documented |
| `0x00860E40` | thread access counter: leave |  |  | the last one calls `0x00DD7300` | documented |
| `0x00860F40` | bone position in the root's frame |  |  |  | documented |
| `0x008635C0` | Raiden: ground action chooser |  |  | not in events (`0x800000`) nor while a hit stop holds: sub-weapon, the light press (string), the Blade Mode-locked attacks `0x100012` / `0x100013`, the strong / special `0x100011`, the light `0x10000F`, the pending `0x10001C`; the jump guard `0x10001B` | documented |
| `0x00864400` | Raiden: play an effect on the soldier he holds |  |  |  | documented |
| `0x00869630` | Blade Mode end: post the BGM exit |  |  | by kind `+0x4C4`: `bgm_Zangeki_Exit`, `_SP_Exit`, `_SP_Ray1_Exit`, `_SP_Ray2_Exit`, `bgm_Datsu_Exit`; kind := 5 | documented |
| `0x008696C0` | add 240 to `+0x524` |  |  |  | documented |
| `0x0086E930` | Raiden: ninja-run gear-up effects |  |  | stage 2 once: effects `0xBA` / `0xB9` (fade 1/15) | documented |
| `0x0086EFB0` | DLC body (`Pl1400` / `Pl1500`): run / jump request |  |  | not Raiden's: 0x100008 / 0x100009 / 0x100003 belong to the DLC state machines (the 0x0085..0x008A vtables are `*Pl1400` / `*Pl1500`); R-00's ninja-run jump is `0x00C07A90` -> action 4 -> 5 | not R-00 |
| `0x0086F370` | Raiden: idle / move action chooser |  |  | the jump / run choosers, then by the stick: walk 0x100001 or run 0x100002 (above 900² unless walking is forced: flags 0x1000000 / 0x10 / ≤ 900²), dodge 0x100017 / 0x100019, double jump 0x100004, 0x10000C; else 0x100007 | documented |
| `0x008714A0` | thrown object: create its physics body |  |  | at the holder's bone, Havok filter layer << 16 plus 3, flags 0x20 / 0x40 | documented |
| `0x00871630` | thrown object: update |  |  | follows the bone until released, then its speed × the decay and the body moved | documented |
| `0x00876530` | state: animation at its end (vt+0x320, 1/60) |  |  |  | documented |
| `0x00877430` | state: copy the owner's `+0x341C` to `+0x524` |  |  |  | documented |
| `0x008774A0` | state: apply `+0x524` (`0x00B7AB30`) |  |  |  | documented |
| `0x008779B0` | state: may leave |  |  | not in the kinds 9 / 0xC / 0xD / 0xF, no held target and the motion finished | documented |
| `0x00877AD0` | state: face the stored yaw |  |  |  | documented |
| `0x00878130` | fixed list: push |  |  |  | middleware |
| `0x008781B0` | fixed list: reset |  |  |  | middleware |
| `0x0088FAA0` | Raiden: Zandatsu targets in reach |  |  | soldiers alive with a datsu target, not more than 3 m below (unless allowed), within the radius and the yaw window | documented |
| `0x0089C390` | Raiden: Zandatsu transition check (standard body) |  |  | not in the prologue's no-Zandatsu state: targets within 10 m / π; first time the prompt (`0x0085C270`, 2 s); then the nearest target, the `datsuTransitionCheck` rays (1 m up / 10 m down and 1.5 m) decide the short (6) or jump (5) Zandatsu | documented |
| `0x0089D610` | `DatsuJump::CollisionCheck` |  |  | ray from a to b; the nearest hit on a body that is not a phantom nor a flag-0x40 object | documented |
| `0x008A0770` | held object when its `+0x34` is set |  |  |  | documented |
| `0x008A07C0` | lock record of an owner (480) |  |  | within reach and active | documented |
| `0x008A20E0` | sub-weapon: hand offset by kind |  |  | 1 / 4 (0, −0.03, 0); 7 (0, 0, −0.1) rotated −90°; 10 (0, 0, −0.2) rotated 180° | documented |
| `0x008A23D0` | sub-weapon: item id by kind |  |  | hashes for kinds 1 / 2 / 3 / 4 / 7 / 10 | documented |
| `0x008A2740` | light press pending |  |  |  | documented |
| `0x008A2760` | strong press pending |  |  |  | documented |
| `0x008A4F80` | motion request record copy (A) |  |  |  | documented |
| `0x008A50C0` | motion request record copy (B) |  |  |  | documented |
| `0x008A5FC0` | sub-weapon: attach to the hand |  |  | part 6 on bone 0x700 with `0x008A20E0`'s offset | documented |
| `0x008A6450` | sub-weapon: has ammo / may use |  |  | the item's vt+0x44 / vt+0x3C | documented |
| `0x008A66B0` | Raiden: leave the attack state |  |  | releases the lock, resets the colour scale | documented |
| `0x008AA950` | Blade Mode end: post the BGM exit (2) |  |  | as `0x00869630` | documented |
| `0x008AA9E0` | add 240 to `+0x524` (2) |  |  |  | documented |
| `0x008AAA30` | set 10 on `+0x190` vt+8 |  |  |  | documented |
| `0x008ABC80` | Raiden: start an attack action |  |  | remembers the previous action (`+0x5414`), leaves the old, requests the id | documented |
| `0x008ABE00` | Raiden: light / strong starts |  |  | 0x20002 / 0x20003 | documented |
| `0x008ABF00` | Raiden: light / strong in the air |  |  | 0x20004 / 0x20005 | documented |
| `0x008ABFD0` | Raiden: attack after a dash |  |  | 0x20006 / 0x20005 | documented |
| `0x008AC1F0` | Raiden: use the sub-weapon |  |  | `0x80004` with the hand attach | documented |
| `0x008B7810` | state: may end (Custom Body variant) |  |  |  | documented |
| `0x008B8630` | state: copy `+0x341C` to `+0x524` (2) |  |  |  | documented |
| `0x008B86A0` | state: apply `+0x524` (2) |  |  |  | documented |
| `0x008B8BB0` | state: may leave (2) |  |  |  | documented |
| `0x008B8CC0` | state: face the stored yaw (2) |  |  |  | documented |
| `0x008B9DA0` | Raiden: attack chooser |  |  | air light / strong, ground light / strong, sub-weapon, dash attacks: 0x20000 / 0x20001 … | documented |
| `0x008C23E0` | Raiden: Zandatsu targets in reach (Custom Body) |  |  | as `0x0088FAA0` without the cut test | documented |
| `0x008C8C50` | Raiden: air action chooser |  |  | Blade Mode `0x90000`, the attack chooser, the air dash `0x10005`, the ninja-run air `0x10004`, the fall `0x10002`; else `0xE0000` | documented |
| `0x008CE550` | Raiden: Zandatsu transition check (Custom Body / pl1500) |  |  | prompt sound `core_se_btl_char_datsu_in_pl1500`; short when the target is ≤ 2.3 m up | documented |
| `0x008D1370` | `DatsuJump::CollisionCheck` (2) |  |  | flag mask 0x60 | documented |
| `0x008D7570` | empty |  |  |  | documented |
| `0x008D7B20` | red-black tree: rotate left |  |  |  | middleware |
| `0x008D7B70` | red-black tree: rotate right |  |  |  | middleware |
| `0x008D7BC0` | red-black tree: next |  |  |  | middleware |
| `0x008D7D10` | id table: find a record |  |  | 15-word records | documented |
| `0x008D7D70` | id table: record data |  |  |  | documented |
| `0x008D7DB0` | id table: word 4 |  |  |  | documented |
| `0x008D7DF0` | id table: word 5 in seconds |  |  | −1 kept | documented |
| `0x008D7E50` | id table: word 6 in seconds |  |  | −1 kept | documented |
| `0x008D7EB0` | id table: word 7 in seconds |  |  |  | documented |
| `0x008D7F00` | id table: word 8 in seconds |  |  |  | documented |
| `0x008D7F50` | id table: word 9 |  |  |  | documented |
| `0x008D7F90` | id table: word 10 |  |  |  | documented |
| `0x008D7FD0` | id table: word 11 |  |  |  | documented |
| `0x008D8010` | id table: word 12 |  |  |  | documented |
| `0x008D8050` | id table: word 13 |  |  |  | documented |
| `0x008D87E0` | red-black tree: insert fix-up |  |  |  | middleware |
| `0x008D90B0` | red-black tree: insert |  |  |  | middleware |

### Physics glue: CharacterControl and RigidBodyCollision over Havok (0x008D93A0..0x008F4FE0)
`CharacterControl` is the game's character capsule over Havok: either an `hkpCharacterProxy` (`CharacterProxy`, a phantom shape cast each step) or, with `+0x16C` bit 4, an `hkpCharacterRigidBody` (`CharacterRigidBody`); `+0xF8` height, `+0xFC` radius, `+0x100` layer, `+0x110` the collision filter's sub-layer (5 bits), `+0xF0` the owner, `+0xD0` the velocity, `+0x90` / `+0xA0` the capsule centre and the owner position, `+0x128..+0x130` the point collectors; child controls at `+0x54` follow every setter. `RigidBodyCollision` is the per-object collection of Havok rigid bodies built from an object's `.hkx` (motion type, quality, layer from the body name such as `buran_wall`, transforms applied from the object's bones). Every Havok access is wrapped in the world's thread lock (`0x004066F0` … `0x00DD7320`). The port replaces all of it with its own capsule and Rapier bodies (`player/physics.rs`, `blade/physics.rs`), so these rows are `replaced`; the values are kept here for reference.

| Address | Name | Bytes | Owner (vtable slot) | What it does | Status |
|---|---|---|---|---|---|
| `0x008D93A0` | interned string table: add / reference |  |  | under a lock: the entry by hash, else a copy of the text (ref-counted) | middleware |
| `0x008D9490` | red-black tree: erase |  |  |  | middleware |
| `0x008E0AE0` | CharacterControl: set `+0x10C` |  |  |  | replaced |
| `0x008E0AF0` | CharacterControl: gravity on / off |  |  | clearing the vertical speed when it turns off | replaced |
| `0x008E0B70` | CharacterControl: set `+0x1C0` |  |  |  | replaced |
| `0x008E0B80` | CharacterControl: set `+0x1C4` / `+0x1C8` |  |  |  | replaced |
| `0x008E0BA0` | CharacterControl: set `+0x1CC` |  |  |  | replaced |
| `0x008E0BB0` | CharacterControl: set `+0x1D0` |  |  |  | replaced |
| `0x008E0BE0` | CharacterControl: clear the velocity |  |  |  | replaced |
| `0x008E0C00` | CharacterControl: set the velocity |  |  |  | replaced |
| `0x008E0C30` | CharacterControl: set the horizontal velocity |  |  | x and z only | replaced |
| `0x008E0CE0` | CharacterControl: frame displacement |  |  | current − previous position | replaced |
| `0x008E0DC0` | CharacterControl: free the point collectors |  |  |  | replaced |
| `0x008E0E30` | CharacterControl: half the radius |  |  |  | replaced |
| `0x008E10D0` | empty |  |  |  | documented |
| `0x008E1740` | hkpCharacterProxyCinfo defaults |  |  | Havok's defaults (0.05, 10, π/2, …; field names inferred) | middleware |
| `0x008E1970` | CharacterProxyListener constructor |  |  |  | replaced |
| `0x008E1B90` | CharacterProxy: process contact unless the body has flag 0x2000 |  |  |  | replaced |
| `0x008E1C60` | CharacterControl: mark `+0x168` bit 4 |  |  |  | replaced |
| `0x008E1C70` | CharacterControl: suspend (with children) |  |  | `+0x168` bit 2 | replaced |
| `0x008E1CC0` | CharacterControl: resume (with children) |  |  |  | replaced |
| `0x008E1D30` | CharacterControl: shape |  |  | proxy phantom or rigid body | replaced |
| `0x008E1D50` | CharacterControl: position |  |  |  | replaced |
| `0x008E1E10` | CharacterControl: set position |  |  |  | replaced |
| `0x008E24A0` | rigid body: property mask |  |  |  | replaced |
| `0x008E2520` | CharacterControl: set the collision filter (with children) |  |  |  | replaced |
| `0x008E2620` | CharacterControl: collision filter |  |  |  | replaced |
| `0x008E26E0` | CharacterControl: set the layer (with children) |  |  | filter = layer << 16 + sub-layer | replaced |
| `0x008E2760` | CharacterControl: mark state 2 when bit 8 |  |  |  | replaced |
| `0x008E28A0` | CharacterControl: proxy cinfo read-back |  |  |  | replaced |
| `0x008E29C0` | set a body's `+0x70` vector |  |  |  | replaced |
| `0x008E29F0` | CharacterControl: enabled flag |  |  | `+0x16C` bit 1 | replaced |
| `0x008E2FE0` | hkpCharacterRigidBodyCinfo defaults |  |  | 100, 1000, 60°, 0.5, 20, −0.1, 10, 0.1 (field names inferred) | middleware |
| `0x008E3C10` | CharacterControl: disable (with children) |  |  | filter sub-layer 0x1F, velocity cleared | replaced |
| `0x008E3CF0` | CharacterControl: capsule centre from the owner position |  |  | owner + offset + (radius + keep distance) up, rotated by the owner's frame (proxy) or half height (rigid body) | replaced |
| `0x008E4020` | CharacterControl: owner position from the capsule centre |  |  | inverse of `0x008E3CF0` | replaced |
| `0x008E43F0` | CharacterControl: teleport with rotation (with children) |  |  |  | replaced |
| `0x008E4580` | CharacterControl: teleport (with children) |  |  | optionally clearing the velocity | replaced |
| `0x008E4780` | `CharacterControl::setRadius` |  |  | rebuilds the capsule; keeps the bottom in place; the radius must stay below half the height | replaced |
| `0x008E49E0` | `CharacterControl::setHeight` |  |  | the capsule's ends from the height (≥ 2 × radius + 0.01), the centre kept on the ground | replaced |
| `0x008E4F60` | rigid body: collidable filter info |  |  |  | replaced |
| `0x008E5270` | CharacterControl: set body flags (with children) |  |  |  | replaced |
| `0x008E5370` | CharacterControl: clear body flags (with children) |  |  |  | replaced |
| `0x008E5610` | CharacterControl: set property bits (with children) |  |  |  | replaced |
| `0x008E5720` | CharacterControl: clear property bits (with children) |  |  |  | replaced |
| `0x008E59C0` | CharacterControl: set quality bits (with children) |  |  |  | replaced |
| `0x008E5AC0` | CharacterControl: clear quality bits (with children) |  |  |  | replaced |
| `0x008E5C50` | CharacterControl: set the sub-layer |  |  |  | replaced |
| `0x008E5E20` | CharacterControl: build a test shape |  |  | sphere, capsule (0.05 margin) or cylinder of the current size (optionally grown by the keep distance) | replaced |
| `0x008E6C60` | CharacterControl: collision off / on |  |  | parks the sub-layer at 0x1F and restores it | replaced |
| `0x008E6D00` | CharacterControl: enable at the owner |  |  | the owner's rotation (Z, Y, X) and position, filter restored, `+0x194` = 1, `+0x198` / `+0x19C` = 1000 | replaced |
| `0x008E6FE0` | CharacterControl: set the bodies' user flags |  |  |  | replaced |
| `0x008E7400` | CharacterControl: set a body's word `+0x14` |  |  |  | replaced |
| `0x008E8420` | `CharControl::createCharacterProxy` |  |  | the phantom with the shape and filter, up = −gravity, max slope 60°, keep distance 0.02, the properties reset, `CharacterProxy` + listener | replaced |
| `0x008E90C0` | CharacterControl: create the character rigid body |  |  | max slope 70°, keep distance 0.02, `CharacterRigidBody` + listener, added to the world | replaced |
| `0x008EA0B0` | point collector: reset after 32 |  |  |  | replaced |
| `0x008EA110` | hkpAllCdPointCollector destructor |  |  |  | middleware |
| `0x008EAC10` | `CharacterControl::checkClosestPoints` |  |  | a phantom of the shape at a point; the summed penetration pushes out of all contacts | replaced |
| `0x008EAF70` | `CharacterControl::checkLinearCast` |  |  | casts the shape from the current to a target position; the first hit fraction gives the stop | replaced |
| `0x008EB9C0` | CharacterControl: create the point collectors |  |  | two `CharacterControlPointCollector`, one `ContactPointCollector` | replaced |
| `0x008EBAF0` | point collector destructor |  |  |  | middleware |
| `0x008EBCD0` | CharacterControl: create |  |  | proxy or rigid body, gravity = world gravity × 5, the owner and position; registers with the physics manager | replaced |
| `0x008EC660` | CharacterControl: create (wrapper) |  |  |  | replaced |
| `0x008ED304` | RigidBodyCollision: any body touching |  |  |  | replaced |
| `0x008ED474` | RigidBodyCollision: enable / disable bodies by name |  |  |  | replaced |
| `0x008ED654` | RigidBodyCollision: all bodies by name active |  |  |  | replaced |
| `0x008F01E0` | RigidBodyCollision: park every body (filter 0x1F) |  |  |  | replaced |
| `0x008F03A0` | RigidBodyCollision: set / clear body property 10 |  |  |  | replaced |
| `0x008F0450` | RigidBodyCollision: set / clear property 10 by name |  |  |  | replaced |
| `0x008F0EA0` | physics world: step lock |  |  |  | replaced |
| `0x008F0F00` | physics world: release |  |  |  | replaced |
| `0x008F0FA0` | RigidBodyCollision: apply to each body (A) |  |  |  | replaced |
| `0x008F1040` | RigidBodyCollision: apply to each body (B) |  |  |  | replaced |
| `0x008F12D0` | RigidBodyCollision: apply to each body (C) |  |  |  | replaced |
| `0x008F1600` | RigidBodyCollision: apply to each body (D) |  |  |  | replaced |
| `0x008F18C0` | RigidBodyCollision: apply to each body (E) |  |  |  | replaced |
| `0x008F1F80` | RigidBodyCollision: remove from the world |  |  | `HkRemovePhysicsSystem` command | replaced |
| `0x008F2390` | rigid body: set motion type |  |  | Havok motion types: 0 → dynamic (1, object flag 4 set), 1 → keyframed (4), 2 → box inertia (3), else fixed (5) | replaced |
| `0x008F2440` | RigidBodyCollision: set motion type by name |  |  |  | replaced |
| `0x008F2520` | RigidBodyCollision: set motion type by body name |  |  |  | replaced |
| `0x008F2630` | RigidBodyCollision: release a constraint |  |  |  | replaced |
| `0x008F2A60` | rigid body: dynamic |  |  |  | replaced |
| `0x008F2B00` | RigidBodyCollision: dynamic by name |  |  |  | replaced |
| `0x008F2B20` | RigidBodyCollision: dynamic by body name |  |  |  | replaced |
| `0x008F2CD0` | RigidBodyCollision: make all bodies moving quality |  |  | quality type 4; optional damping 1 / 1, max speed 200 / 160 | replaced |
| `0x008F2EA0` | RigidBodyCollision: make all bodies critical quality |  |  | quality type 5 | replaced |
| `0x008F3030` | rigid body: keyframed |  |  |  | replaced |
| `0x008F30E0` | RigidBodyCollision: keyframed by name |  |  |  | replaced |
| `0x008F32A0` | rigid body: layer from its name |  |  | default 1 (0xB with mass), material table, `buran_wall` → 0x1F with the flag | replaced |
| `0x008F33D0` | rigid body: set the transform from its bone / the object |  |  |  | replaced |
| `0x008F3840` | rigid body: set the transform (scaled) |  |  |  | replaced |
| `0x008F3970` | RigidBodyCollision: set all motion types |  |  |  | replaced |
| `0x008F3C70` | RigidBodyCollision: all dynamic |  |  |  | replaced |
| `0x008F3C80` | RigidBodyCollision: all keyframed |  |  |  | replaced |
| `0x008F3CB0` | RigidBodyCollision: `applyTransformFromObject` |  |  |  | replaced |
| `0x008F40F0` | RigidBodyCollision: `setAllTransform` |  |  |  | replaced |
| `0x008F4670` | RigidBodyCollision constructor |  |  |  | replaced |
| `0x008F46D0` | RigidBodyCollision destructor |  |  |  | replaced |
| `0x008F4760` | RigidBodyCollision: add a body (bone attached) |  |  | properties, friction / restitution / damping from the material, layer, the bone frame, max impulse 1.5 | replaced |
| `0x008F4FE0` | RigidBodyCollision: add a body (object frame) |  |  |  | replaced |

### Physics glue 2: Havok bodies ↔ model parts, physics systems, the ray-cast manager (0x008F5990..0x00907560)
More of `RigidBodyCollision` (mapping Havok bodies to the model's parts — `mappingHk2Parts` — and back, the `hkAttr` user data `MainAttrValue` / `FlagValue` / `VersusFilter` / `EmMovePass`), the physics system container and group manager, shape vertex / triangle extraction for bounds, and the ray-cast manager (`RayCastFactory`, 1000 work records, five worker queues, `TtV_CAST_MANAGER_UPDATE` in the frame). All of it is Havok glue the port replaces with its own collision (`collision.rs`) and Rapier, so the rows are `replaced`; the `hkAttr` names and bit meanings are kept here for reference.

| Address | Name | Bytes | Owner (vtable slot) | What it does | Status |
|---|---|---|---|---|---|
| `0x008F5990` | RigidBodyCollision: push bone poses to keyframed bodies |  |  | per body its bone frame (or the object's), velocities to reach it in one frame (1/60 × time scale), applied in a batch | replaced |
| `0x008F5CD0` | rigid body: pose from its bone or the object |  |  |  | replaced |
| `0x008F6410` | RigidBodyCollision: build from a physics system |  |  | resets each body's properties, `hkAttr` read, attaches by bone (`0x008F4760`) or object frame (`0x008F4FE0`); unknown bones logged | replaced |
| `0x008F71E0` | RigidBodyCollision: `mappingHk2Parts` |  |  | bone parts follow their bodies (dynamic bodies only), bodies without a bone drive the object | replaced |
| `0x008F7700` | RigidBodyCollision: map bodies to parts by mode |  |  | 0 all, 1 only the root (`mappingHk2PartsNullOnly`) | replaced |
| `0x008F7780` | rigid body: owner object |  |  |  | replaced |
| `0x008F7F00` | rigid body: owner handle release |  |  |  | replaced |
| `0x008F7F80` | rigid body: owner handle |  |  |  | replaced |
| `0x008F80D0` | bounds: extend 8 directions by a point |  |  | the support values along the box diagonals | replaced |
| `0x008F8280` | bounds: add a vertex list |  |  |  | replaced |
| `0x008F8320` | vertex list: centroid |  |  |  | replaced |
| `0x008F84A0` | body list: notify the owner |  |  |  | replaced |
| `0x008F8AC0` | rigid body: attach the user data (0xB0 bytes) |  |  | for rigid bodies and phantoms | replaced |
| `0x008F8C00` | rigid body user data: set the flag word |  |  |  | replaced |
| `0x008F8C50` | rigid body user data: flag word |  |  |  | replaced |
| `0x008F8CF0` | rigid body user data: test flags |  |  |  | replaced |
| `0x008F8D20` | bounds: add a compressed mesh's chunks |  |  | 12- or 16-byte vertices | replaced |
| `0x008F8E50` | compressed mesh: centroid |  |  |  | replaced |
| `0x008F9010` | body list: remove an owner |  |  |  | replaced |
| `0x008F92A0` | rigid body: read `hkAttr` |  |  | the scene node's `hkAttr` attribute group (`hkxAttributeGroup` in the `.hkx`): `MainAttrValue` (attribute, `+0x2C`), `FlagValue` (flags, `+0x30`, the bits the parkour probes test), `VersusFilter` (filter with flag 0x40), `EmMovePass` 0 → flag 0x80 (enemies pass); the port reads the first two (`collision.rs` `hk_attrs`) | replaced |
| `0x008F95B0` | rigid body user data: set flags (locked) |  |  |  | replaced |
| `0x008F9610` | rigid body user data: set / clear flag bits |  |  |  | replaced |
| `0x008F9810` | shape: collect mesh vertices and triangles |  |  |  | replaced |
| `0x008F9A20` | shape: collect convex vertices and faces |  |  |  | replaced |
| `0x008F9FC0` | bounds: add a convex shape |  |  |  | replaced |
| `0x008FA0A0` | shape: collect convex vertices |  |  |  | replaced |
| `0x008FA1E0` | convex shape: centroid |  |  |  | replaced |
| `0x008FA330` | allocated array: free |  |  |  | middleware |
| `0x008FA3A0` | allocated array: reserve |  |  |  | middleware |
| `0x008FA520` | keyframed body: velocities to a target pose |  |  | linear (Δ × 1/dt) and angular (axis × 2·acos(w) / dt) unless already within 0.001 | replaced |
| `0x008FA810` | keyframed body: drive to its bone |  |  | for motion type 4 | replaced |
| `0x008FAC40` | shape bounds by type (mesh / list / convex) |  |  |  | replaced |
| `0x008FACA0` | shape geometry by type |  |  |  | replaced |
| `0x008FAD00` | shape centroid by type |  |  |  | replaced |
| `0x008FAE70` | ImpactHistory: allocate (64 units) |  |  |  | replaced |
| `0x008FAF50` | ImpactHistory array destructor |  |  |  | middleware |
| `0x008FAFD0` | shape bounds by type (with a matrix) |  |  |  | replaced |
| `0x008FB0F0` | shape geometry by type (with a matrix) |  |  |  | replaced |
| `0x008FB1D0` | shape centroid by type (with a matrix) |  |  |  | replaced |
| `0x008FBA60` | 4×4 matrix copy |  |  |  | middleware |
| `0x008FD480` | register three Havok classes |  |  |  | middleware |
| `0x008FD4D0` | rigid body: layer from material flags |  |  | 0x20000 / 0x40000 / 0x400000 / 0x800 / 0x2000000 → 0x1B, 0x4000 → 0x16, 0x10 → 0x14, 0x200 → 2 | replaced |
| `0x008FD620` | empty |  |  |  | documented |
| `0x008FD780` | HkSystemGroupManager: destroy |  |  |  | replaced |
| `0x008FD890` | HkSystemGroupManager: destroy (2) |  |  |  | replaced |
| `0x008FE850` | HkSystemGroupManager: create |  |  | 4093 group ids in a free list | replaced |
| `0x008FE990` | empty |  |  |  | documented |
| `0x00900320` | physics body: apply linear impulse when dynamic |  |  |  | replaced |
| `0x00900350` | physics body: apply angular impulse when dynamic |  |  |  | replaced |
| `0x009003E0` | clear four words |  |  |  | middleware |
| `0x00900480` | empty |  |  |  | documented |
| `0x00900940` | phantom: add a listener |  |  |  | replaced |
| `0x009009C0` | physics body: set name |  |  |  | replaced |
| `0x00900A90` | physics body: set collision filter |  |  |  | replaced |
| `0x00900B00` | physics body: collision filter |  |  |  | replaced |
| `0x00900BD0` | physics body: add to the world |  |  |  | replaced |
| `0x00900CA0` | physics body: release with listeners |  |  |  | replaced |
| `0x00901540` | physics body: set the sub-layer |  |  |  | replaced |
| `0x00901900` | physics body: set transform |  |  |  | replaced |
| `0x00903BF0` | allocated array: free (listeners) |  |  |  | middleware |
| `0x00903C60` | allocated array: free (overlap listeners) |  |  |  | middleware |
| `0x00903CD0` | allocated array: reserve (listeners) |  |  |  | middleware |
| `0x00903DD0` | allocated array: reserve (overlap listeners) |  |  |  | middleware |
| `0x00903ED0` | phantom listener lists: create |  |  |  | replaced |
| `0x00904240` | phantom listener array destructor |  |  |  | middleware |
| `0x009042A0` | phantom overlap listener array destructor |  |  |  | middleware |
| `0x00904370` | HkPhysicsSystemContainer: remove from the world |  |  |  | replaced |
| `0x009043A0` | HkPhysicsSystemContainer: set the system |  |  |  | replaced |
| `0x009043E0` | HkPhysicsSystemContainer: has a system |  |  |  | replaced |
| `0x009043F0` | HkPhysicsSystemContainer: clear |  |  |  | replaced |
| `0x00904420` | HkPhysicsSystemContainer constructor |  |  |  | replaced |
| `0x00904440` | HkPhysicsSystemContainer destructor |  |  |  | replaced |
| `0x00904650` | HkPhysicsSystemContainer: add to a world |  |  |  | replaced |
| `0x00904680` | HkPhysicsSystemContainer: unlock bodies |  |  |  | replaced |
| `0x00904750` | physics system: user property by key |  |  |  | replaced |
| `0x00904840` | physics system: apply the bodies' user properties |  |  | keys 0x2001..0x2009 into the user data words | replaced |
| `0x00904CF0` | ray-cast record: set the filter callback |  |  |  | replaced |
| `0x00904D20` | ray-cast record: set the filter and a vector |  |  |  | replaced |
| `0x00904D60` | clear a word |  |  |  | middleware |
| `0x009050E0` | pointer array: allocate n (aligned) |  |  |  | middleware |
| `0x009053F0` | ray-cast work: finish |  |  | done flags, the hit body's index | replaced |
| `0x009054F0` | ray-cast work: kind |  |  |  | replaced |
| `0x00905500` | ray-cast work: lock the hit body |  |  |  | replaced |
| `0x00905560` | ray-cast work: unlock the hit body |  |  |  | replaced |
| `0x009056A0` | ray-cast work: set a ray |  |  | from, to, filter with bit 0x8000 set, callbacks | replaced |
| `0x00905720` | ray-cast work: ray result |  |  | hit point (lerped by the fraction), normal, body, phantom, from, to | replaced |
| `0x00905900` | ray-cast work: set a ray (2) |  |  |  | replaced |
| `0x00905980` | ray-cast work: linear-cast result |  |  |  | replaced |
| `0x00905B30` | ray-cast work: sphere-cast result |  |  |  | replaced |
| `0x00905CE0` | ray-cast handle: release |  |  |  | replaced |
| `0x00905D10` | ray-cast manager: init |  |  | `RayCastFactory` pool, 1000 records, five queues of 1000 | replaced |
| `0x00905E50` | ray-cast manager: release a handle |  |  |  | replaced |
| `0x009060A0` | world: cast a ray (locked) |  |  |  | replaced |
| `0x00906150` | world: linear cast (locked) |  |  |  | replaced |
| `0x009062B0` | world: closest points |  |  |  | replaced |
| `0x009062F0` | world: linear cast |  |  |  | replaced |
| `0x00906810` | `RayCastWork::get` |  |  | the result by kind | replaced |
| `0x00907360` | ray-cast manager: update |  |  | spreads the queued casts over the worker threads (4 or 5) and runs them (`TtV_CAST_MANAGER_UPDATE`) | replaced |
| `0x009074A0` | ray-cast manager: wait |  |  |  | replaced |
| `0x00907560` | ray-cast handle: result |  |  |  | replaced |

### Physics glue 3: the Havok ray-cast manager's works and the rigid body wrapper (0x00907640..0x009163A0)
`HavokRayCastManager` work kinds: `RayCastSingleHitWork` (1), `RayCastMultiHitWork` (2), `RayCastLinearWork` (4, a shape cast), `RayCastClosestPointsWork` (3, a phantom of a sphere / capsule / cylinder / box / mesh at a pose — what `Collision*::detectionForPenetration` uses). Works are queued per worker thread, run in the frame's cast update, and read back by handle; immediate versions run on the stack. The rigid body wrapper (`+0x2C` collision filter with the 5-bit sub-layer, `0x1F` = off; `+0x194` / `+0x196` damping halves, `+0x1FE`) and the body-name helpers (number suffixes, extension hash) follow. All replaced by the port's own collision queries.

| Address | Name | Bytes | Owner (vtable slot) | What it does | Status |
|---|---|---|---|---|---|
| `0x00907640` | ray-cast handle: sphere-cast result |  |  | kind 4 only | replaced |
| `0x00907860` | RayCastSingleHitWork: new |  |  |  | replaced |
| `0x009078E0` | ray-cast manager: free all works |  |  |  | replaced |
| `0x00907BB0` | ray-cast manager: retire finished works |  |  |  | replaced |
| `0x00907DC0` | ray-cast manager: register a work |  |  | at most `+0x70`; logs when full | replaced |
| `0x00908250` | ray-cast work: queue on this thread |  |  | priority, a worker's queue (`DAT_01B35E78`) | replaced |
| `0x00908310` | `RayCastWork::set` |  |  | ray or linear by kind | replaced |
| `0x009083C0` | ray-cast work: `setClosestPoints` |  |  | a phantom of the shape with the filter, collisions off except the query | replaced |
| `0x00908EF0` | ray-cast work: `setLinearCast` |  |  |  | replaced |
| `0x0090A5D0` | ray filter: skip bodies of hidden / flagged owners |  |  |  | replaced |
| `0x0090A690` | ray filter: body belongs to a group |  |  |  | replaced |
| `0x0090B090` | ray-cast manager: shutdown |  |  |  | replaced |
| `0x0090B130` | ray cast now (single hit) |  |  |  | replaced |
| `0x0090BBA0` | closest points: box at a pose |  |  |  | replaced |
| `0x0090BFF0` | closest points: capsule |  |  |  | replaced |
| `0x0090C1F0` | closest points: cylinder |  |  |  | replaced |
| `0x0090C370` | closest points: sphere |  |  |  | replaced |
| `0x0090C7A0` | closest points: a body's shape |  |  |  | replaced |
| `0x0090CA20` | linear cast: sphere |  |  |  | replaced |
| `0x0090DC50` | ray cast now (wrapper) |  |  |  | replaced |
| `0x0090E3F0` | RayCastMultiHitWork destructor |  |  |  | replaced |
| `0x0090E490` | RayCastLinearWork constructor |  |  |  | replaced |
| `0x0090E510` | RayCastLinearWork destructor |  |  |  | replaced |
| `0x0090E5B0` | RayCastClosestPointsWork constructor |  |  |  | replaced |
| `0x0090E620` | RayCastClosestPointsWork destructor |  |  |  | replaced |
| `0x0090E700` | point collector copy |  |  |  | middleware |
| `0x0090E820` | closest points now: capsule |  |  | used by `CollisionCapsule::detectionForPenetration` | replaced |
| `0x0090E940` | closest points now: cylinder |  |  |  | replaced |
| `0x0090EA60` | closest points now: sphere |  |  |  | replaced |
| `0x0090EC70` | closest points now: mesh |  |  |  | replaced |
| `0x0090EEA0` | linear cast now: sphere |  |  | the hits copied out | replaced |
| `0x0090EF80` | RayCastMultiHitWork: new |  |  |  | replaced |
| `0x0090F3B0` | `HavokRayCastManager::set` (ray) |  |  | creates a single or multi-hit work | replaced |
| `0x0090FA30` | ray-cast manager: queue a sphere cast |  |  |  | replaced |
| `0x0090FB00` | ray-cast manager: queue a sphere cast (record) |  |  |  | replaced |
| `0x0090FD80` | closest points now: box |  |  |  | replaced |
| `0x00910180` | ray hit collector copy |  |  |  | middleware |
| `0x00910A40` | set a pointer |  |  |  | middleware |
| `0x00910A70` | rigid body: set motion type |  |  |  | replaced |
| `0x00910AB0` | copy a pointer |  |  |  | middleware |
| `0x00910AC0` | set a pointer (2) |  |  |  | middleware |
| `0x00910AF0` | pointers differ |  |  |  | middleware |
| `0x00910DA0` | empty |  |  |  | documented |
| `0x00911CE0` | rigid body: activate |  |  |  | replaced |
| `0x00911DC0` | rigid body: position |  |  |  | replaced |
| `0x00911E50` | rigid body: rotation |  |  |  | replaced |
| `0x00911F60` | rigid body: position and rotation |  |  |  | replaced |
| `0x00912480` | rigid body: deactivate |  |  |  | replaced |
| `0x00912530` | rigid body: set motion type unless fixed (5) |  |  |  | replaced |
| `0x00912660` | body table: entry |  |  |  | replaced |
| `0x00912680` | body table: entry id |  |  |  | replaced |
| `0x00912890` | body table: add inactive bodies to the world |  |  |  | replaced |
| `0x00912930` | name: number after a tag |  |  | `strtol` of n characters | replaced |
| `0x009129A0` | name: number after a tag (3 then 2 digits) |  |  |  | replaced |
| `0x00912B40` | body name contains |  |  |  | replaced |
| `0x00912B70` | body name contains a tag followed by a digit |  |  |  | replaced |
| `0x00912BF0` | body name extension hash equals |  |  |  | replaced |
| `0x00912C40` | body name: bone id |  |  | unless tagged, the hex number after the bone tag (−1 none, 0xFFF the root) | replaced |
| `0x00912D80` | rigid body: set filter and update |  |  |  | replaced |
| `0x00912DD0` | rigid body: collisions off |  |  | sub-layer 0x1F | replaced |
| `0x00912F30` | rigid body: is active |  |  |  | replaced |
| `0x00913100` | rigid body: set filter if changed |  |  |  | replaced |
| `0x00913180` | rigid body: refresh filter |  |  |  | replaced |
| `0x00913410` | rigid body: set a damping |  |  |  | replaced |
| `0x009135A0` | rigid body: set damping half |  |  |  | replaced |
| `0x009138F0` | rigid body: apply impulse at a point |  |  |  | replaced |
| `0x00913AF0` | rigid body: mass |  |  |  | replaced |
| `0x00913C30` | rigid body: centre of mass |  |  |  | replaced |
| `0x00913CE0` | rigid body: motion state |  |  |  | replaced |
| `0x00913ED0` | rigid body: set transform |  |  |  | replaced |
| `0x00914F10` | rigid body: keyframed or fixed |  |  | motion types 4 / 5 | replaced |
| `0x00915420` | rigid body: speed |  |  |  | replaced |
| `0x00915780` | rigid body: set transform (handle) |  |  |  | replaced |
| `0x00915860` | rigid body user data: frame |  |  |  | replaced |
| `0x009158D0` | rigid body user data: set bits in word n |  |  |  | replaced |
| `0x00915930` | rigid body user data: clear bits in word n |  |  |  | replaced |
| `0x00915990` | rigid body user data: word n |  |  |  | replaced |
| `0x00915BB0` | rigid body user data: set word n |  |  |  | replaced |
| `0x00915C00` | rigid body user data: set word n (2) |  |  |  | replaced |
| `0x00915CB0` | rigid body: set velocities |  |  |  | replaced |
| `0x00915D20` | rigid body: set both dampings |  |  |  | replaced |
| `0x00915D60` | rigid body: linear velocity |  |  |  | replaced |
| `0x00915D80` | rigid body: angular velocity |  |  |  | replaced |
| `0x00915DA0` | rigid body: set linear velocity (non-zero) |  |  |  | replaced |
| `0x00915E00` | rigid body: set angular velocity (non-zero) |  |  |  | replaced |
| `0x00915E60` | rigid body: set a damping (handle) |  |  |  | replaced |
| `0x00915E80` | rigid body: set max linear speed |  |  |  | replaced |
| `0x00915EC0` | rigid body: set max angular speed |  |  |  | replaced |
| `0x00915EF0` | rigid body: set damping half (handle) |  |  |  | replaced |
| `0x00915F10` | rigid body: set linear damping |  |  |  | replaced |
| `0x00915F60` | rigid body: set angular damping |  |  |  | replaced |
| `0x00915FB0` | rigid body: set `+0x1FE` |  |  |  | replaced |
| `0x00916030` | rigid body: mass (handle) |  |  |  | replaced |
| `0x00916190` | rigid body: apply impulse (handle) |  |  |  | replaced |
| `0x009161B0` | rigid body: apply impulse at a point (copy) |  |  |  | replaced |
| `0x00916260` | rigid body: make keyframed debris |  |  | damping 1 / 1, max speeds 200 / 160 | replaced |
| `0x00916340` | rigid body: collisions on |  |  |  | replaced |
| `0x00916360` | rigid body: collisions off (handle) |  |  |  | replaced |
| `0x00916370` | rigid body: collisions off (direct) |  |  |  | replaced |
| `0x009163A0` | rigid body: is active (handle) |  |  |  | replaced |

### Physics glue 4: rigid body lists, model work releases, Steam (0x00916410..0x009820D0)
`RigidBodyList` (records of 0x18: the body, its bone link, the connect map `+0x1814`) applies the rigid body wrapper's setters to all its bodies; `RigidBodyCollisionListener` hooks a body's contact events. Then a few release helpers of model work records (0x00980xxx) and the Steam glue (`SteamAPI_Init`, remote storage, `CSteamAchievements` with the `ACH_FILE_R_00_CLEAR_01`.. table). Physics rows are `replaced`; Steam is middleware the port does not use.

| Address | Name | Bytes | Owner (vtable slot) | What it does | Status |
|---|---|---|---|---|---|
| `0x00916410` | rigid body (handle): name contains |  |  |  | replaced |
| `0x00916440` | rigid body (handle): extension hash equals |  |  |  | replaced |
| `0x00916460` | rigid body (handle): name tag followed by a digit |  |  |  | replaced |
| `0x00916480` | rigid body (handle): bone id |  |  | 0xFFF without | replaced |
| `0x009164E0` | rigid body (handle): set filter if changed |  |  |  | replaced |
| `0x00916500` | rigid body (handle): set filter |  |  |  | replaced |
| `0x00916530` | rigid body (handle): refresh filter |  |  |  | replaced |
| `0x009165D0` | rigid body: listener's owner |  |  |  | replaced |
| `0x00916660` | rigid body: notify the listener's owner |  |  |  | replaced |
| `0x00916970` | RigidBodyList: any body collides |  |  |  | replaced |
| `0x00916D50` | RigidBodyList: centre of mass (each) |  |  |  | replaced |
| `0x00916DE0` | RigidBodyList: total mass |  |  |  | replaced |
| `0x00917420` | RigidBodyList: all keyframed |  |  | motion type 4 | replaced |
| `0x009174C0` | RigidBodyList: all dynamic |  |  | motion type 1 | replaced |
| `0x00917560` | RigidBodyList: all fixed |  |  | motion type 5 | replaced |
| `0x00917600` | RigidBodyList: remove from the world |  |  | or only deactivate | replaced |
| `0x00917740` | RigidBodyList: release |  |  |  | replaced |
| `0x00917BD0` | rigid body: set property bits and refresh |  |  |  | replaced |
| `0x00917CD0` | rigid body user data: flag word |  |  |  | replaced |
| `0x00917CF0` | rigid body user data: set flags and refresh |  |  |  | replaced |
| `0x00917F30` | rigid body user data: set word 4 bits and refresh |  |  |  | replaced |
| `0x009182D0` | rigid body: restore the stored sub-layer |  |  |  | replaced |
| `0x009183C0` | rigid body: set sub-layer |  |  |  | replaced |
| `0x00918440` | rigid body: set layer |  |  |  | replaced |
| `0x009184C0` | rigid body: filter |  |  |  | replaced |
| `0x00918520` | rigid body: stop (zero velocities) unless fixed |  |  |  | replaced |
| `0x00918630` | rigid body: linear and angular velocity |  |  |  | replaced |
| `0x00918920` | rigid body: linear velocity |  |  |  | replaced |
| `0x00918990` | rigid body: set linear velocity |  |  |  | replaced |
| `0x00918B10` | rigid body: set angular velocity |  |  |  | replaced |
| `0x00918EC0` | rigid body: apply linear impulse |  |  |  | replaced |
| `0x009190D0` | rigid body: apply impulse at a point |  |  |  | replaced |
| `0x00919270` | rigid body: settle (zero a residual motion) |  |  |  | replaced |
| `0x00919310` | rigid body cinfo copy |  |  |  | middleware |
| `0x0091A1C0` | rigid body user data: clear words 0x15..0x1F |  |  |  | replaced |
| `0x0091A490` | rigid body (handle): stop |  |  |  | replaced |
| `0x0091A4E0` | rigid body (handle): velocities |  |  |  | replaced |
| `0x0091A5E0` | rigid body (handle): linear velocity |  |  |  | replaced |
| `0x0091A620` | rigid body (handle): set linear velocity |  |  |  | replaced |
| `0x0091A6D0` | rigid body (handle): set angular velocity |  |  |  | replaced |
| `0x0091A7E0` | rigid body (handle): `0x00918D40` |  |  |  | replaced |
| `0x0091A820` | rigid body (handle): apply linear impulse |  |  |  | replaced |
| `0x0091A880` | rigid body (handle): apply impulse at a point |  |  |  | replaced |
| `0x0091A8B0` | rigid body (handle): restore the sub-layer |  |  |  | replaced |
| `0x0091A900` | rigid body (handle): bone id equals |  |  |  | replaced |
| `0x0091A930` | rigid body (handle): set sub-layer |  |  |  | replaced |
| `0x0091A950` | rigid body (handle): set sub-layer (direct) |  |  |  | replaced |
| `0x0091A9A0` | rigid body (handle): set layer (direct) |  |  |  | replaced |
| `0x0091A9D0` | rigid body (handle): filter |  |  |  | replaced |
| `0x0091A9E0` | rigid body (handle): fixed |  |  | motion type 5 | replaced |
| `0x0091AA00` | rigid body (handle): keyframed or fixed |  |  |  | replaced |
| `0x0091AA30` | rigid body (handle): keyframed |  |  |  | replaced |
| `0x0091AB40` | RigidBodyList: `0x00918D40` on all |  |  |  | replaced |
| `0x0091ABD0` | RigidBodyList: impulse at a point on all |  |  |  | replaced |
| `0x0091AC60` | RigidBodyList: linear impulse on all |  |  |  | replaced |
| `0x0091ACF0` | RigidBodyList: collisions on / off |  |  |  | replaced |
| `0x0091ADF0` | RigidBodyList: set property bits on all |  |  |  | replaced |
| `0x0091AFB0` | RigidBodyList: set flags on all |  |  |  | replaced |
| `0x0091B370` | RigidBodyList: union of flags |  |  |  | replaced |
| `0x0091B870` | RigidBodyList: set word 4 bits on all |  |  |  | replaced |
| `0x0091C130` | RigidBodyList: set user word 0x21 on all |  |  |  | replaced |
| `0x0091C3E0` | RigidBodyList: set user word n on all |  |  |  | replaced |
| `0x0091C550` | RigidBodyList: set user word n on all (2) |  |  |  | replaced |
| `0x0091C6C0` | RigidBodyList: set sub-layer on all |  |  |  | replaced |
| `0x0091C760` | RigidBodyList: set layer on all |  |  |  | replaced |
| `0x0091CDA0` | RigidBodyList: body to its bone |  |  | the part's frame from its body | replaced |
| `0x0091D010` | RigidBodyList: bone to its body |  |  | the part's frame (with the room offset) | replaced |
| `0x0091D140` | RigidBodyList: add a body |  |  |  | replaced |
| `0x0091D1D0` | RigidBodyList: add the first body of a system |  |  |  | replaced |
| `0x0091D410` | rigid body user data: set word 4 and refresh |  |  |  | replaced |
| `0x0091D480` | rigid body user data: set word 5 and refresh |  |  |  | replaced |
| `0x0091D4F0` | rigid body: settle (locked) |  |  |  | replaced |
| `0x0091D550` | rigid body: transform |  |  |  | replaced |
| `0x0091D5E0` | RigidBodyCollisionListener constructor |  |  |  | replaced |
| `0x0091DF60` | rigid body (handle): transform |  |  |  | replaced |
| `0x0091E520` | RigidBodyList: set user word 4 on all |  |  |  | replaced |
| `0x0091E980` | RigidBodyList: bones to bodies |  |  |  | replaced |
| `0x0091EA00` | RigidBodyList: bodies to bones |  |  |  | replaced |
| `0x0091F210` | RigidBodyList destructor |  |  |  | replaced |
| `0x0091F260` | rigid body: set angular damping and settle |  |  |  | replaced |
| `0x00980110` | model work record: reset |  |  |  | middleware |
| `0x009804B0` | model work record: release (arrays of 0xB0) |  |  |  | middleware |
| `0x009809A0` | model work: release |  |  |  | middleware |
| `0x00980DA0` | model work part: release (arrays of 0x110) |  |  |  | middleware |
| `0x00980EC0` | model work slot: release |  |  |  | middleware |
| `0x009817E0` | model work slots: release |  |  |  | middleware |
| `0x00981860` | model work slots: bind to a model by id |  |  |  | middleware |
| `0x009818F0` | model work slots: clear |  |  |  | middleware |
| `0x00981CB0` | Steam: init |  |  | `SteamAPI_Init`, remote storage | middleware |
| `0x00981D10` | Steam: unlock an achievement |  |  | name from the table (`ACH_FILE_R_00_CLEAR_01`, …), then store | middleware |
| `0x00981D70` | Steam callback: run |  |  |  | middleware |
| `0x00981D80` | Steam callback: run with a result |  |  |  | middleware |
| `0x00981DA0` | Steam callback: size |  |  |  | middleware |
| `0x00981DD0` | Steam callback: run (2) |  |  |  | middleware |
| `0x00981DE0` | Steam callback: run with a result (2) |  |  |  | middleware |
| `0x00981E00` | Steam callback: size (2) |  |  |  | middleware |
| `0x00981E30` | Steam callback: run (3) |  |  |  | middleware |
| `0x00981E40` | Steam callback: run with a result (3) |  |  |  | middleware |
| `0x00981E60` | Steam callback: size (3) |  |  |  | middleware |
| `0x009820D0` | CSteamAchievements constructor |  |  | the stats received / stored / achievement stored callbacks, the app id | middleware |

### Game system 2: Steam, archive mounts, mouse menus, save data, options, BGM status, sound tables, splines (0x009821A0..0x009D4730)
The PC layer and the game system's data: archive mounting (`data000..` table `0x0188DB38`: patch DATs as `.edat`, the rest as `.cpk`; sound streams from `0x0188DB80`), the mouse cursor over menu hit boxes, the save data (a 0x8EE0-byte block kept twice, `DataSave` thread, `Documents\MGR\SaveData`), the graphic options file (`GraphicOption`, 0x30 bytes), the BGM director's stealth / battle posts, and the collision-sound tables (event by the two objects' class masks and the material). The port has its own VFS, saves and audio (`docs/game.md`, `save.rs`, `mgrr-audio::bgm`), so rows the port replaces say so.

| Address | Name | Bytes | Owner (vtable slot) | What it does | Status |
|---|---|---|---|---|---|
| `0x009821A0` | Steam: start the achievements |  |  | the app id, `CSteamAchievements` (60 achievements) | middleware |
| `0x00982200` | Steam: shutdown |  |  | unregisters the callbacks, `SteamAPI_Shutdown` | middleware |
| `0x00982280` | Steam: per-frame step |  |  | init, then wait for the stats, then run callbacks | middleware |
| `0x00982310` | mount the sound stream archives |  |  | `%s.cpk` from the table `0x0188DB80` (`sound/stream…`), skipping disabled entries | replaced |
| `0x00982480` | mount the data archives |  |  | each entry of `0x0188DB38`: ids 5..8 are patches (`%s.edat`), else `%s.cpk` from the ROM / HDD path | replaced |
| `0x009825F0` | file system init |  |  | CRI file system limits (10 handles, 0x80 loaders, 0x2800 …), then the data and sound mounts | replaced |
| `0x00982690` | file system shutdown |  |  |  | replaced |
| `0x009826A0` | file system: close the loaders |  |  |  | replaced |
| `0x009826D0` | empty |  |  |  | documented |
| `0x009827A0` | mouse hit box: point inside |  |  | when the box is enabled (`+8` bit 0) | documented |
| `0x00982AB0` | mouse hit box: state |  |  | 0 idle → 1 hover (left button down in the box) / 3 (right); 2 / 4 while held or still inside | documented |
| `0x00982BF0` | mouse menu: drag direction |  |  | the cursor moved past the box's size → 1..4 (up / down / right / left) | documented |
| `0x00982F00` | mouse hit box: find by id |  |  |  | documented |
| `0x009832C0` | mouse menu: update |  |  | keeps three cursor positions (`0x00CAD4F0` / `0x00CAD560`), each box's state, the pressed ids queued, a drag over 50 px gives a direction | partial |
| `0x00983FD0` | release list A: remove an id |  |  |  | middleware |
| `0x009841C0` | release list B: remove an id |  |  |  | middleware |
| `0x00984620` | HUD values: any dirty |  |  |  | documented |
| `0x00984650` | HUD slot n |  |  |  | documented |
| `0x00984670` | HUD slot n: clear |  |  |  | documented |
| `0x009846C0` | HUD values: flush dirty |  |  | calls the setters `0x00CB68B0` / `0x00CB6470` / `0x00CB6D30` | documented |
| `0x00984A00` | HUD values: flush `+0x24` |  |  | `0x00CB5F10` | documented |
| `0x00984F50` | lock-free stack push |  |  |  | middleware |
| `0x00985150` | lock-free stack push (2) |  |  |  | middleware |
| `0x009853F0` | lock-free stack pop |  |  |  | middleware |
| `0x009855F0` | lock-free stack pop (2) |  |  |  | middleware |
| `0x00987DD0` | load queue: push a request |  |  |  | middleware |
| `0x009880B0` | model load queue: hide the navigation object |  |  | the mesh `nr_navi_obj` of a new model hidden (flags) and queued | documented |
| `0x00989190` | empty |  |  |  | documented |
| `0x009891A0` | empty |  |  |  | documented |
| `0x009891B0` | empty |  |  |  | documented |
| `0x0098E6D0` | empty |  |  |  | documented |
| `0x0098E6E0` | empty |  |  |  | documented |
| `0x0099A2E0` | flag `DAT_01B3922C` set |  |  |  | documented |
| `0x0099A390` | format into 32 bytes |  |  |  | middleware |
| `0x0099A460` | format into 16 bytes |  |  |  | middleware |
| `0x009C3BA0` | empty |  |  |  | documented |
| `0x009C3E30` | save block: clear a section |  |  | 0 = the main one (0x600 bytes and the item counters), 1 / 2 = the DLC stories' (0xC0 each); shared tails | replaced |
| `0x009C4020` | save block: clear the 40 words at `+0x9CC` |  |  |  | replaced |
| `0x009C4120` | save block: clear the progress section |  |  | 0 = story (phase table, 0x2020 bytes), 1 / 2 = DLC (start phases 10 / 0xF and 0xB / 0x10); chapter slots to −1 | replaced |
| `0x009C42F0` | key configuration defaults |  |  | W S A D, 9, space, mouse 1 / 2, … (PC bindings) | documented |
| `0x009C44E0` | save data: read a section |  |  | 0 the header (or the name), 1 the 0x30-byte settings, 2 the 0x1800-byte block, 3 the 0x3D0 block | replaced |
| `0x009C4980` | save data: copy by mode |  |  | 1 all, 4 money merge (BP added, capped 9,999,999), 5 / 6 / 7 partial | replaced |
| `0x009C4B00` | set the current menu mode |  |  |  | documented |
| `0x009C4B40` | phase: save kind |  |  | 0xE02 → 3, 0xE03 → 4, Sam / DLC phases by the DLC state, other phases 1 or 2 by the phase tables (the kinds' meaning inferred) | documented |
| `0x009C4BF0` | current phase: save kind |  |  |  | documented |
| `0x009C5300` | colour × brightness option |  |  | the option (0..10) × 0.2 | documented |
| `0x009C5530` | save data: story chapter |  |  | from the phase group bits 0x100..0x700 → 1..7, 0xC00 / 0xD00 → 8 / 9 (the chapter reading inferred) | documented |
| `0x009C5600` | difficulty in effect |  |  | 0 in VR / special phases, else the saved difficulty | documented |
| `0x009C56D0` | save slot summary |  |  | chapter, play time in seconds, counts of collected items, BP | replaced |
| `0x009C5F50` | create a directory path |  |  | recursively | replaced |
| `0x009C6470` | allocate the system work (0x3C) |  |  |  | middleware |
| `0x009C6540` | Steam / trophy: unlock |  |  | not in DLC phases unless the matching ones; bit set in `DAT_01B737B4` | middleware |
| `0x009C66E0` | options defaults |  |  | camera speed 10, sensitivities 5, the language and the pad type, the key configuration | replaced |
| `0x009C6770` | apply the options |  |  | vibration and invert flags into `DAT_01BEA094`, the three volumes × 0.1 | replaced |
| `0x009C6930` | on leaving menu mode 0..6, unlock achievement 0x10..0x14 / 0x35 / 0x39 (inferred) |  |  |  | middleware |
| `0x009C7170` | slot table reset |  |  |  | replaced |
| `0x009C7930` | write `GraphicOption` |  |  | `%USERPROFILE%\Documents\MGR\SaveData\GraphicOption` (0x30 bytes) | replaced |
| `0x009C7A20` | read `GraphicOption` |  |  | defaults when missing (2, 2, 0, 1, brightness 5, 0, 1, 1, 1, 1) | replaced |
| `0x009C7B50` | save system init |  |  |  | replaced |
| `0x009C7C00` | save system shutdown |  |  |  | replaced |
| `0x009C7C20` | apply the loaded save |  |  | costume, wig and blade per story (main / DLC 1 / DLC 2), the flag sets restored | replaced |
| `0x009C8150` | read `GraphicOption` (2) |  |  |  | replaced |
| `0x009C8280` | new game data |  |  | progress, collection and option sections reset, the copy kept at `DAT_01B6EFE0` | replaced |
| `0x009C8520` | save data: commit by mode |  |  | 0 / 1 / 4 store the player state, 2 new game, 3 checkpoint copy (play counter, capped) | replaced |
| `0x009C8B00` | save data: start the `DataSave` thread |  |  |  | replaced |
| `0x009C8BA0` | save data: write a slot |  |  |  | replaced |
| `0x009C8C00` | save data: request a save |  |  | not in VR modes; checkpoint state 3 for 120 frames | replaced |
| `0x009C9410` | empty |  |  |  | documented |
| `0x009C9490` | BGM status: stealth |  |  | posts `bgm_p%03x_statusSB_stealth` once (status 4) | replaced |
| `0x009C94E0` | BGM status: battle |  |  | posts `bgm_p%03x_statusSB_battle` once (status 5) | replaced |
| `0x009CA1B0` | sound table: entry of an object |  |  | by object id and part, falling back by class (player, enemies, bosses, items) | documented |
| `0x009CA8A0` | play a sound by name on a slot |  |  |  | documented |
| `0x009CAB20` | collision sound table: find (masks, material, masks) |  |  | 24-byte records | documented |
| `0x009CABD0` | collision sound table: find (masks, masks) |  |  | 32-byte records | documented |
| `0x009CAE00` | sound request record reset |  |  |  | documented |
| `0x009CB4F0` | play a sound table event at a point |  |  |  | documented |
| `0x009CB5A0` | set the BGM volume |  |  | option × 0.1 → the dB table `0x0188F4E8` (−96.3 below 0) | replaced |
| `0x009CB610` | set the SE volume |  |  |  | replaced |
| `0x009CB680` | set the voice volume |  |  |  | replaced |
| `0x009CB9F0` | collision sound: event by masks |  |  |  | documented |
| `0x009CBA50` | collision sound: event of a pair |  |  | not for class 0x90000; once flags (bit 2 needs a hit, bit 1 not between equals); 128 recent pairs kept to avoid repeats | documented |
| `0x009CC2E0` | collision sound: post both sides |  |  | the event of A on B and of B on A at the contact | documented |
| `0x009CC420` | collision sound: post both sides (2) |  |  |  | documented |
| `0x009CD310` | global flag set A: test bit |  |  | `DAT_01BEA080` | documented |
| `0x009CE370` | empty |  |  |  | documented |
| `0x009CE380` | empty |  |  |  | documented |
| `0x009CE390` | empty |  |  |  | documented |
| `0x009CE4A0` | copy the current light set into the draw constants |  |  |  | documented |
| `0x009CEF70` | global flag set B: test bit |  |  | `DAT_01BEA09C` | documented |
| `0x009CF0E0` | empty |  |  |  | documented |
| `0x009CF0F0` | release an effect when active |  |  |  | documented |
| `0x009CF300` | EspControllerBullet destructor |  |  |  | documented |
| `0x009D18A0` | set `+0x44` |  |  |  | documented |
| `0x009D18F0` | flag bits at `+0x30`: set / clear |  |  |  | documented |
| `0x009D1E40` | sound: event is a voice / ambience exception |  |  | a list of `0xD00xx` / `0xE008x` ids | documented |
| `0x009D1F40` | play a sound table event for an object |  |  |  | documented |
| `0x009D2B00` | `Spline<float>` destructor |  |  |  | middleware |
| `0x009D2F00` | `Spline<float>`: build |  |  | natural cubic spline coefficients from n ≥ 3 values | middleware |
| `0x009D3240` | `Spline<float>`: evaluate |  |  |  | middleware |
| `0x009D4730` | effect controller: stop and release |  |  |  | documented |

### Motion: seq track readers, motion / control node pools, sound glue (0x00E40240..0x00E4FFF0)
The `<motion>_seq.bxm` tracks are read by one loader per track (`EffectTrack`, `SeTrack`, `FlagsTrack`, `SpeedTrack`, `VibTrack`, `MeshTrack`, `AttackTrack`, the names in the table at `0x018CFA18`): `SeqNum` records, each with `LayerFlag`, `StartTime`, `SeqFlag`, `LayerNo` (→ the layer mask `1 << n`) and its own fields; every `StartTime` is snapped with floor(t × K + c) / K (K at `0x016CCF88`). The motion graph is built from pooled nodes (`Animation::Motion::Node` / `NodePlay` / `NodeBlend` / `NodeParallel` / `NodeGridBlend` / `NodeRingBlend`, `Animation::Control::Node`) whose handles come from a 256-generation slot table.

| Address | Name | Bytes | Owner (vtable slot) | What it does | Status |
|---|---|---|---|---|---|
| `0x00E40240` | motion work: set the post-control work |  |  | logs when one is already set | documented |
| `0x00E403F0` | read a record's id `+8` |  |  |  | documented |
| `0x00E40750` | motion fade: start |  |  | negative time = hold (state 1); 0 = done at once (state 3, weight 1); else state 2 over the time | documented |
| `0x00E40AA0` | 12-word record copy |  |  |  | middleware |
| `0x00E41350` | comb sort (pointer array) |  |  | gap × 10 / 13 with a comparator | middleware |
| `0x00E415E0` | node list: insert after a node |  |  |  | documented |
| `0x00E41770` | AttackTrack record copy (tail) |  |  |  | documented |
| `0x00E41880` | call vt+0x10 |  |  |  | middleware |
| `0x00E41890` | call vt+8 |  |  |  | middleware |
| `0x00E418A0` | call vt+0xC |  |  |  | middleware |
| `0x00E41BA0` | `Animation::Motion::NodeListener` destructor |  |  |  | documented |
| `0x00E41C10` | `Animation::Motion::NodeListener` destructor (2) |  |  |  | documented |
| `0x00E41CA0` | empty |  |  |  | documented |
| `0x00E41CB0` | empty |  |  |  | documented |
| `0x00E41CC0` | empty |  |  |  | documented |
| `0x00E41CE0` | `Animation::PostControl::Work` destructor |  |  |  | documented |
| `0x00E41D00` | EffectTrack record: read |  |  | `StartTime`, `SeqFlag`, `EffDataType`, `EffDataId`, `EffNo`, `PartsNo`, `ControlType`, `Scale`, `OffsetX/Y/Z`, layer | documented |
| `0x00E41FC0` | SeTrack record: read |  |  | `StartTime`, `SeqFlag`, `EventName` (0x30 chars), `PartsNo`, `Flag`, layer | documented |
| `0x00E42180` | FlagsTrack record: read |  |  | `StartTime`, `EndTime`, `Config`, `Flag0`, `Flag1`, `FreeArg`, layer | documented |
| `0x00E42370` | SpeedTrack record: read |  |  | `StartTime`, `EndTime`, `SeqFlag`, `Speed` (default 1), layer | documented |
| `0x00E42550` | AttackTrack record: read |  |  | `StartTime`, `EndTime`, `SeqFlag`, `No`, `Shape`, `Dir`, `Power`, `PartsNo` (−1 default), `Offset`, `Rot`, `Size` (default 1, 1, 1), layer | documented |
| `0x00E42820` | VibTrack record: read |  |  | `StartTime`, `SeqFlag`, `Length` (default 10), `LeftForceBegin` / `End`, `RightForceBegin` / `End`, layer | documented |
| `0x00E42A30` | MeshTrack record: read |  |  | `StartTime`, `SeqFlag`, `MeshAct`, `MeshNo` (4 entries), layer | documented |
| `0x00E42BF0` | `Animation::Control::NodeListener` destructor |  |  |  | documented |
| `0x00E42CB0` | motion player work: reset |  |  | speed 1, fade times −1 | documented |
| `0x00E42E10` | RTTI type |  |  |  | middleware |
| `0x00E42EE0` | handle table: release a handle |  |  | generation checked; logs stale or bad handles | documented |
| `0x00E431E0` | node: unlink from its parent and siblings |  |  |  | documented |
| `0x00E433A0` | node: add a child after a sibling |  |  |  | documented |
| `0x00E43440` | node: unlink (2) |  |  |  | documented |
| `0x00E434D0` | handle table: new handle |  |  | the next free slot, handle = (generation << 16 or slot) << 8, generation wraps at 256 | documented |
| `0x00E43710` | EffectTrack array: resize |  |  | records of 0x30 | middleware |
| `0x00E43800` | SeTrack array: resize |  |  | 0x44 | middleware |
| `0x00E43900` | FlagsTrack array: resize |  |  | 0x20 | middleware |
| `0x00E439F0` | SpeedTrack array: resize |  |  | 0x14 | middleware |
| `0x00E43B00` | VibTrack array: resize |  |  | 0x1C | middleware |
| `0x00E43C00` | MeshTrack array: resize |  |  | 0x20 | middleware |
| `0x00E43F00` | intrusive list: append |  |  |  | middleware |
| `0x00E44030` | intrusive list: append with owner |  |  |  | middleware |
| `0x00E440E0` | `Animation::Motion::Node` destructor |  |  |  | documented |
| `0x00E44100` | node: append a child |  |  |  | documented |
| `0x00E441C0` | `Animation::Motion::NodeListener` destructor (3) |  |  |  | documented |
| `0x00E44210` | listener: detach from its node |  |  |  | documented |
| `0x00E442C0` | listener: attach when the node has flag 0x100 |  |  |  | documented |
| `0x00E44430` | `Animation::Control::NodeListener` destructor (2) |  |  |  | documented |
| `0x00E44520` | `Animation::Motion::NodeBlend` constructor |  |  | weights 1 | documented |
| `0x00E44590` | RTTI type (NodeBlend) |  |  |  | middleware |
| `0x00E445A0` | NodeBlend: blend parameter `+0xA8` |  |  |  | documented |
| `0x00E445C0` | `Animation::Motion::NodeParallel` constructor |  |  |  | documented |
| `0x00E44620` | RTTI type |  |  |  | middleware |
| `0x00E44660` | RTTI type |  |  |  | middleware |
| `0x00E446A0` | RTTI type |  |  |  | middleware |
| `0x00E446C0` | RTTI type |  |  |  | middleware |
| `0x00E44C10` | node pool: new NodeParallel |  |  | 0x98 bytes, a handle; logs when the pool is full | documented |
| `0x00E44CE0` | node pool: new NodePlay |  |  | 0x144 bytes | documented |
| `0x00E44DB0` | node pool: new NodeGridBlend |  |  | 0xB0 bytes | documented |
| `0x00E44E80` | node pool: new NodeRingBlend |  |  | 0xB0 bytes | documented |
| `0x00E450F0` | control node pool: new node |  |  | 0x20 bytes | documented |
| `0x00E45200` | AttackTrack array: resize |  |  | 0x40 | middleware |
| `0x00E453D0` | motion unit: node handlers init |  |  | 16 slot handlers | documented |
| `0x00E45490` | `Animation::Control::Node` destructor |  |  |  | documented |
| `0x00E454D0` | `Animation::Motion::NodePlay` destructor |  |  | frees its curve work | documented |
| `0x00E45520` | Motion node destructor (A) |  |  |  | documented |
| `0x00E45540` | Motion node destructor (B) |  |  |  | documented |
| `0x00E45560` | Motion node destructor (C) |  |  |  | documented |
| `0x00E45580` | Motion node destructor (D) |  |  |  | documented |
| `0x00E456F0` | seq: read `EffectTrack` |  |  |  | documented |
| `0x00E457C0` | seq: read `SeTrack` |  |  |  | documented |
| `0x00E45890` | seq: read `FlagsTrack` |  |  |  | documented |
| `0x00E45960` | seq: read `SpeedTrack` |  |  |  | documented |
| `0x00E45A30` | seq: read `VibTrack` |  |  |  | documented |
| `0x00E45B00` | seq: read `MeshTrack` |  |  |  | documented |
| `0x00E45E70` | seq: read `AttackTrack` |  |  |  | documented |
| `0x00E46040` | seq: free all track arrays |  |  |  | documented |
| `0x00E46170` | seq: reset all track arrays |  |  |  | documented |
| `0x00E46830` | sound engine init settings |  |  | pools 0x40 / 0x100 / 0x100, 8, 0x10, 0x40000 | middleware |
| `0x00E46880` | empty |  |  |  | documented |
| `0x00E46890` | empty |  |  |  | documented |
| `0x00E468A0` | sound: stop all |  |  | `AK::SoundEngine::StopAll` | middleware |
| `0x00E4A010` | sound object: post its event |  |  | by name or id; keeps the name | replaced |
| `0x00E4A120` | sound object: set position |  |  | and optionally a callback | replaced |
| `0x00E4A830` | sound: set the listener |  |  | position, front and top (debug lines when enabled) | replaced |
| `0x00E4AEB0` | sound: set the SE volume value |  |  |  | replaced |
| `0x00E4AED0` | sound: set the voice volume value |  |  |  | replaced |
| `0x00E4AEF0` | sound: set the BGM volume value |  |  |  | replaced |
| `0x00E4F880` | sound banks: load the BGM banks |  |  | the `bnk` entries whose names contain `BGM` / `bgm` | replaced |
| `0x00E4F930` | sound banks: unload the BGM banks |  |  |  | replaced |
| `0x00E4FA00` | sound bank list: init |  |  |  | replaced |
| `0x00E4FF40` | sound banks: load the other banks |  |  |  | replaced |
| `0x00E4FFF0` | sound banks: unload the other banks |  |  |  | replaced |

### Sound manager over Wwise, listener presets, event slots (0x00E50140..0x00E7A6E0)
The game's sound manager (`0x00E5DA00` in the frame): sound objects posting Wwise events at a position or a bone (handles in 256-generation slot tables), the `BGM_ch0` object, bank lists, the volume buses (`Volume_Master` / `BGM` / `SE` / `VOICE` / `ENV`) and the listener: eight presets from `ListenerPreset.bxm` (`Offset`, `Rot`, `PartsNo`, `OffsetType`, `Flag`, `DistGain`, `DistOffset`, a name), blended over time between two presets, with distances scaled by `DistGain` / `DistOffset`. The port has its own engine (`mgrr-audio`), so these rows are `replaced`. The event work's slots (8 records of 0x34 at `DAT_01DDA500`) close the range.

| Address | Name | Bytes | Owner (vtable slot) | What it does | Status |
|---|---|---|---|---|---|
| `0x00E50140` | sound: distance-scaled emitter position |  |  | moves the emitter along the listener ray by the preset's gain and offset (min 1 m) | replaced |
| `0x00E50370` | sound object: obstruction / room state |  |  | from the room test at its position | replaced |
| `0x00E503D0` | sound list C: init |  |  |  | replaced |
| `0x00E50890` | listener presets: init |  |  | 8 presets named by index, gain 1 | replaced |
| `0x00E50930` | listener presets: read `ListenerPreset.bxm` |  |  |  | replaced |
| `0x00E50B50` | listener: from the camera (follow mode) |  |  | the eye, pulled toward Raiden by `DAT_01DD9548` m, facing the look point | replaced |
| `0x00E50E70` | listener: from the camera |  |  | eye, front, up | replaced |
| `0x00E51030` | listener preset: camera-relative offset |  |  |  | replaced |
| `0x00E51310` | listener preset: offset from a bone |  |  | the bone's position with the preset offset (or the reverse with flag 2) | replaced |
| `0x00E51770` | listener preset: between camera and bone |  |  | the offset as a fraction of the camera-to-bone distance | replaced |
| `0x00E51D80` | sound banks: load (presets, other, BGM) |  |  |  | replaced |
| `0x00E51DB0` | sound banks: unload |  |  |  | replaced |
| `0x00E54F70` | sound object: create its Wwise object |  |  | by name or id on the BGM channel | replaced |
| `0x00E55460` | sound object: update position |  |  | from its owner, bone or the listener; distance scaling | replaced |
| `0x00E55590` | sound object: update position (2) |  |  |  | replaced |
| `0x00E587B0` | BGM channel: init |  |  | the `BGM_ch0` object, the BGM volume value | replaced |
| `0x00E58D90` | SE object pools: init |  |  | volumes reset | replaced |
| `0x00E58E40` | sound handle: set position |  |  |  | replaced |
| `0x00E58ED0` | sound handle: valid |  |  |  | replaced |
| `0x00E58FB0` | sound object: release |  |  |  | replaced |
| `0x00E59000` | sound object: per-frame update |  |  | play on start, owner-gone stop, position, obstruction | replaced |
| `0x00E59490` | listener: apply the current preset |  |  |  | replaced |
| `0x00E59520` | listener: blend two presets |  |  | position, front and up lerped by the blend time, distance gains too | replaced |
| `0x00E59840` | sound handle: set position (2) |  |  |  | replaced |
| `0x00E59850` | sound handle: valid (2) |  |  |  | replaced |
| `0x00E598C0` | sound manager: init |  |  | Wwise pools and settings, presets, pools, BGM | replaced |
| `0x00E5BBA0` | sound: post an event on a new object |  |  |  | replaced |
| `0x00E5BE80` | sound objects: free finished ones |  |  |  | replaced |
| `0x00E5C000` | sound game object: find or create (owner, bone, kind) |  |  | reference counted | replaced |
| `0x00E5C9A0` | listener: per-frame update |  |  | follow mode, preset blend timer | replaced |
| `0x00E5CA30` | sound objects: call on all / one handle |  |  |  | replaced |
| `0x00E5CB10` | sound objects: call on all / one handle (2 args) |  |  |  | replaced |
| `0x00E5D1C0` | BGM: volume and finished objects |  |  | `Volume_BGM` | replaced |
| `0x00E5D2E0` | SE: volumes and object updates |  |  | `Volume_SE`, `Volume_VOICE`, `Volume_ENV` | replaced |
| `0x00E5D4E0` | sound object: attach at a position / bone |  |  |  | replaced |
| `0x00E5D880` | sound: master volume and listener |  |  | `Volume_Master`, the listener's room state | replaced |
| `0x00E5DA00` | sound manager: frame |  |  | Wwise render, listener, objects, SE, BGM | replaced |
| `0x00E5DAD0` | BGM objects: release all |  |  |  | replaced |
| `0x00E5DC80` | SE objects: release all |  |  |  | replaced |
| `0x00E5DD40` | sound: post an event (global) |  |  |  | replaced |
| `0x00E5DE30` | sound: post an event at a position / bone |  |  |  | replaced |
| `0x00E5DF10` | sound: post an event on an object |  |  |  | replaced |
| `0x00E5E050` | post an event by id |  |  |  | replaced |
| `0x00E5E080` | post an event by id at a position |  |  |  | replaced |
| `0x00E5E0C0` | post an event by id on an object |  |  |  | replaced |
| `0x00E5E130` | post an event by name at a position |  |  |  | replaced |
| `0x00E5E170` | post an event by name on an object |  |  |  | replaced |
| `0x00E5E1B0` | post a BGM event by name |  |  |  | replaced |
| `0x00E5EDE0` | sound list A: free |  |  |  | replaced |
| `0x00E5F050` | sound list C: free |  |  |  | replaced |
| `0x00E5F240` | sound list B: free |  |  |  | replaced |
| `0x00E5FE10` | sound manager: shutdown |  |  |  | replaced |
| `0x00E62A50` | handle table (A): allocate n |  |  |  | middleware |
| `0x00E62AD0` | handle table (A): new handle |  |  |  | middleware |
| `0x00E62B90` | handle table (A): release |  |  |  | middleware |
| `0x00E62C40` | handle table (B): allocate n |  |  |  | middleware |
| `0x00E62CC0` | handle table (B): new handle |  |  |  | middleware |
| `0x00E62D80` | handle table (B): release |  |  |  | middleware |
| `0x00E62E50` | sound object record: new |  |  |  | replaced |
| `0x00E64190` | pool list free (A) |  |  |  | middleware |
| `0x00E64210` | pool list free (B) |  |  |  | middleware |
| `0x00E642B0` | pool list free (C) |  |  |  | middleware |
| `0x00E643A0` | sound entries (0x44): release |  |  |  | replaced |
| `0x00E64470` | sound entries (0x80): release |  |  |  | replaced |
| `0x00E64E00` | sound objects: call on matching |  |  |  | replaced |
| `0x00E64F70` | sound objects: call on matching (2 args) |  |  |  | replaced |
| `0x00E65240` | sound entries (0xA0): release |  |  |  | replaced |
| `0x00E65480` | pool list: free all |  |  |  | middleware |
| `0x00E661B0` | sound groups A: release |  |  |  | replaced |
| `0x00E66380` | sound groups C: release |  |  |  | replaced |
| `0x00E66870` | sound groups B: release |  |  |  | replaced |
| `0x00E678D0` | event key: kind, id, phase / room |  |  | −1 phase → the current phase (kind 2) or room (kind 1) | documented |
| `0x00E6B900` | event pause mode |  |  | 3 when `DAT_01DD9ED4`, else 1 (`model_draw/batches.rs` `e6b900`) | translated |
| `0x00E6B910` | empty |  |  |  | documented |
| `0x00E6C310` | event slots: count playing |  |  | state 3 of the 8 slots | documented |
| `0x00E6C380` | event slots: the n-th playing event's work |  |  |  | documented |
| `0x00E71C60` | event slots: count playing (2) |  |  |  | documented |
| `0x00E71C70` | event: its camera work |  |  | of the n-th playing event, else a default | documented |
| `0x00E723D0` | event slots: find by key |  |  | kind, id, phase; optionally only flagged ones | documented |
| `0x00E77370` | event: current cut |  |  |  | documented |
| `0x00E773A0` | event: current time |  |  | −1 when not playing | documented |
| `0x00E77510` | event: an actor's object |  |  | the event's actor record by name → its handle | documented |
| `0x00E7A5F0` | event: loading or playing |  |  | states 1..5 | documented |
| `0x00E7A6E0` | event: playing |  |  | state 3 | documented |

### Graphics startup, render targets, pass lists, the light manager's blend, phase / system helpers (0x00A200A0..0x00A4C980)
The D3D9 graphics layer: `Graphic::Startup` (`0x00A30E20`: resolution presets 800×600 … 1920×1080, the device, render-target pools, `shader2.dat`'s `hwshader*` / `ModelShaderFixed` / `FilterShaderGather*` pairs), the frame's draw-list registration (`0x00F9AEA0(list, stage, order, …, callback, work)`), screen copies / letterboxing, and the light manager's work blend (`0x00A389E0` per-frame deltas, `0x00A391A0` applying them; Work records of 0xBF0+ bytes: 8 directional lights with colour and angles, ambient, hemisphere, fog). The port draws with wgpu / Bevy, so the D3D rows are `replaced`; the light-manager rows are `documented` (their maths is in `mgrr_stage::light`, `docs/re/lights.md`). The tail holds game-system helpers (phase kinds, the main-loop tail, unique ids).

| Address | Name | Bytes | Owner (vtable slot) | What it does | Status |
|---|---|---|---|---|---|
| `0x00A200A0` | empty |  |  |  | documented |
| `0x00A201F0` | draw pass: full-screen copy |  |  | blend 5 / 0 by the flag, the target, an optional depth state | replaced |
| `0x00A202B0` | draw pass: 2D projection setup |  |  | identity view and the screen projection, states for 2D | replaced |
| `0x00A21070` | graphics: create the device's index buffer (0x14000) |  |  | sets `DAT_01BEA084` bit 0x8000 | replaced |
| `0x00A21100` | render work: free its buffers |  |  |  | replaced |
| `0x00A21250` | render pass table: entry |  |  |  | replaced |
| `0x00A212C0` | draw list: add a callback |  |  | stage 0x49 also to 0x48; skipped unless enabled | replaced |
| `0x00A21750` | draw: clear the main target |  |  |  | replaced |
| `0x00A21780` | graphics: vertex / index pools |  |  | 10 MB minus the frame's needs | replaced |
| `0x00A21830` | graphics: depth targets |  |  | the frame size, 0x400², 0x600² (shadow maps), 8×8 | replaced |
| `0x00A21920` | graphics: render target pool |  |  | glare / blur chain sizes (0x140×0xB0, 0x100², 0x80², 0x40², 0x10² …), per-resolution sets with ¼ / ⅛ / 1/16 copies, 0x400² / 0x600² shadow targets | replaced |
| `0x00A26B90` | graphics: release the shared texture |  |  |  | replaced |
| `0x00A26BB0` | graphics: shutdown |  |  | releases every target, shader and pool | replaced |
| `0x00A27FE0` | screen size changed |  |  |  | replaced |
| `0x00A28070` | screen: aspect-fitted projection |  |  |  | replaced |
| `0x00A281F0` | load a file into the shader table |  |  |  | replaced |
| `0x00A28210` | set the render target (back buffer when lost) |  |  |  | replaced |
| `0x00A28270` | set the viewport |  |  | updates the stored viewport and the device | replaced |
| `0x00A28280` | frame: swap the double-buffered targets |  |  | the current light set's targets, depth, the alternate frame copy | replaced |
| `0x00A28680` | render settings copy |  |  |  | replaced |
| `0x00A28820` | frame begin: swap targets |  |  |  | replaced |
| `0x00A28830` | frame begin: per-frame graphic flags |  |  | event pause mode, the event clock, slow-motion / chapter flags (phases 0x36x / 0x47x set `0x10000`) | documented |
| `0x00A289A0` | any screen effect active |  |  | `+0x35F0` / `+0x35F4` / `+0x35F8` or `DAT_01B84368` set (`model_draw/batches.rs` `a289a0`) | translated |
| `0x00A28B40` | empty |  |  |  | documented |
| `0x00A28B50` | filter enabled |  |  | not with `0x20000` | documented |
| `0x00A28BD0` | 17-word copy |  |  |  | middleware |
| `0x00A28D40` | project a point to the screen rectangle |  |  |  | replaced |
| `0x00A28F00` | box: 36 triangle vertices |  |  | a box of half sizes as 12 triangles | middleware |
| `0x00A29350` | draw a stencil work |  |  |  | replaced |
| `0x00A2A030` | format into 64 bytes |  |  |  | middleware |
| `0x00A2A170` | texture free list: init (1000) |  |  |  | replaced |
| `0x00A2B3A0` | get `+0x10` vector |  |  |  | middleware |
| `0x00A2D740` | light manager: switch off lights by mask |  |  | 1024 light records, under the lock | documented |
| `0x00A2D7F0` | RTTI name `cLightApplyScale` |  |  |  | middleware |
| `0x00A2D800` | `cObject` destructor |  |  |  | documented |
| `0x00A2D8E0` | light record: reset |  |  | colour 1, radius / falloff defaults, category 0x1F | documented |
| `0x00A2D9A0` | light record copy |  |  |  | documented |
| `0x00A2DC20` | object lighting: pick the Work light sets |  |  | four light slots by the object's indices (8 = 0), the colours and directions; in events the event's light slot | documented |
| `0x00A2E730` | draw pass: shadow / filter constants |  |  | sun direction at 5 m from the camera yaw (c192), half-texel sizes (c194), near / far (c193) | replaced |
| `0x00A2EAF0` | draw pass: shadow mask target |  |  |  | replaced |
| `0x00A30560` | depth bias value |  |  | clamp of x + 0x3FF into 0..0x7FF | replaced |
| `0x00A30620` | frame: filter / glare switches |  |  | from the menu and event flags | documented |
| `0x00A30730` | frame: render pass order |  |  | 1, 2 or 4 passes by the screen-effect flags | replaced |
| `0x00A307E0` | frame: update pass switches |  |  |  | replaced |
| `0x00A308F0` | draw list: add to stage (0x49 also 0x48) |  |  |  | replaced |
| `0x00A30940` | frame: register the base passes |  |  | stages 0x15..0x1D | replaced |
| `0x00A30BE0` | frame: register the HUD / effect passes |  |  | stages 1, 2, 4, 6 | replaced |
| `0x00A30E20` | `Graphic::Startup` |  |  | resolution preset 0..5 (800×600, 1024×768, 1280×720, 1366×768, 1680×1050, 1920×1080), device, pools, `shader2.dat` utility shaders, `ModelShaderFixed` / `Weight`, `FilterShaderGather` / `Noise` / `Oculus`; "No Graphic Memory" on failure | replaced |
| `0x00A33150` | set the back buffer as target |  |  |  | replaced |
| `0x00A331D0` | light area list: find by id |  |  |  | documented |
| `0x00A33220` | light area list B: find by id |  |  |  | documented |
| `0x00A33270` | light area list C: find by id |  |  |  | documented |
| `0x00A332C0` | light area list D: find by id |  |  |  | documented |
| `0x00A33310` | light area list E: find by id |  |  |  | documented |
| `0x00A33360` | graphic area at a point |  |  | the first area (of 32 shapes each) containing the point gives its Work pair (index x + y × 256); else the default | documented |
| `0x00A341D0` | `Hw::cOtWork` destructor |  |  |  | replaced |
| `0x00A35200` | light Work: defaults |  |  | 8 lights (colour 1, category 0x1F), fog 10 / 1000 / 0.1 / 5 / 2500, hemisphere, glare 0.15 / 0.4 / 16, exposure 0.2 / 0.005 / 3 / 5 / 0.5, 32 point-light slots | documented |
| `0x00A36040` | light Work record copy |  |  |  | documented |
| `0x00A36510` | light records: allocate |  |  | the first free of 1024 | documented |
| `0x00A380B0` | light record from a GAD light |  |  | position, colour × intensity, range, flags | documented |
| `0x00A381F0` | object: its graphic area |  |  | the area at its position (or its first bone's) | documented |
| `0x00A389E0` | light manager: start a Work blend |  |  | per-frame deltas of every field over the blend frames | translated |
| `0x00A391A0` | light manager: blend step |  |  | while blending adds the deltas; the last frame applies the target Work | translated |
| `0x00A3A790` | screen: letterbox draw |  |  | pillar / letter bars for 16:9 | replaced |
| `0x00A3AB10` | screen: final copy to the back buffer |  |  | brightness colour from the options | replaced |
| `0x00A3AF70` | frame: register the effect passes |  |  | stages 8..0x13 by the enabled bits | replaced |
| `0x00A3D4D0` | debug: draw the area shapes |  |  | stencil works of boxes / quads with a pulsing alpha | replaced |
| `0x00A40C60` | light manager: add a GAD light |  |  | a record, its life, bound to an event actor's bone when set | documented |
| `0x00A424B0` | light manager: set the Work |  |  | immediate or blended over n frames, keeping the sun angles when asked | translated |
| `0x00A43E40` | debug: draw all area shapes |  |  |  | replaced |
| `0x00A46E50` | effect texture free list: instance |  |  |  | replaced |
| `0x00A475D0` | frame: register the scene passes |  |  | pass table `0x018A0940` / `0x018A0900` | replaced |
| `0x00A497E0` | phase id: its group |  |  | the 0x20 group of a phase id (−1 above 0xDF) | documented |
| `0x00A49D40` | game flags: reset |  |  | `DAT_01BEA060..08C` cleared | documented |
| `0x00A4A2D0` | empty |  |  |  | documented |
| `0x00A4A320` | phase is a VR / special phase |  |  | 0xEF3..0xEF7, 0xC08 / 0xC09 | documented |
| `0x00A4A350` | phase is a DLC / extra phase |  |  | 0xD20 / 0xD21, 0xE00.., 0xC71..0xC7F, 0xC00..0xC0F, 0xD71..0xD7F, 0xD20..0xD2F | documented |
| `0x00A4A3D0` | phase is 0xD20 / 0xD21 |  |  |  | documented |
| `0x00A4A4E0` | main loop: frame tail |  |  | objects, ray casts, Steam, sound, UI | documented |
| `0x00A4A570` | restart the process |  |  | `CreateProcessA` of the own exe when requested | middleware |
| `0x00A4A6B0` | pause the game (flag 0x4000) |  |  |  | documented |
| `0x00A4A6D0` | resume the game |  |  |  | documented |
| `0x00A4AE60` | current phase is a DLC / extra phase |  |  |  | documented |
| `0x00A4AED0` | unique id A: next |  |  | wraps at 0x0FFFFFFF to 0x10 | middleware |
| `0x00A4AF30` | unique id B: next (high bit) |  |  |  | middleware |
| `0x00A4AF90` | unique id C: next |  |  |  | middleware |
| `0x00A4B150` | frame timer: 60 fps setup |  |  |  | documented |
| `0x00A4B430` | resource slots: free one |  |  | 64 slots | replaced |
| `0x00A4B460` | resource slots: any used |  |  |  | replaced |
| `0x00A4B480` | resource slots: clear |  |  |  | replaced |
| `0x00A4B4B0` | resource slots: release loaded textures |  |  |  | replaced |
| `0x00A4B560` | resource slots: release all |  |  |  | replaced |
| `0x00A4B740` | pointer array: allocate n |  |  |  | middleware |
| `0x00A4BF60` | load slots: done |  |  | none of the 8 slots still in a loading state (2..0x13) | documented |
| `0x00A4C6C0` | empty |  |  |  | documented |
| `0x00A4C6D0` | screen width × 2 |  |  |  | replaced |
| `0x00A4C6E0` | get `+0x134` |  |  |  | replaced |
| `0x00A4C720` | `Hw::cOtWork` destructor (2) |  |  |  | replaced |
| `0x00A4C810` | load slots: done (bool) |  |  |  | documented |
| `0x00A4C980` | first loaded phase group |  |  |  | documented |

### Main loop, startup / cleanup, HD textures, Bezier paths, shapes, object handles (0x00A4D610..0x00A7F7B0)
The process frame: startup `0x00A52F10` (paths, GameData mount, the job threads `MainJob0` / `MainUpdate`, `Graphic::Startup`, sound, `GameTask`), the main loop `0x00A52510` (pad, objects, render, sound, present) and the cleanup `0x00A52AD0`. HD texture streaming swaps `HTextures/%08x.wtb` in and out. Cubic Bezier paths (control points from a BXM with `PARENTINFO` `ParentId` / `PartsNo` / `HashNo`, arc lengths by Simpson's rule) move objects along routes. `ShapeBase` / `ShapeSphere` / `Cylinder` / `Box` / `Capsule` / `Mesh` are the collision shape descriptions. Object handles (`+0x2C` id, `+0x3C` the object) and the object list's lookups close the range.

| Address | Name | Bytes | Owner (vtable slot) | What it does | Status |
|---|---|---|---|---|---|
| `0x00A4D610` | phase group: first loaded (when set) |  |  |  | documented |
| `0x00A4D630` | object: HD texture flag |  |  | not while a movie plays | documented |
| `0x00A4DBA0` | HD texture: load `HTextures/%08x.wtb` |  |  | marks the texture loaded or missing | replaced |
| `0x00A4DC30` | HD texture: unload |  |  |  | replaced |
| `0x00A4DD00` | red-black tree: free a subtree |  |  |  | middleware |
| `0x00A4EB30` | loading screen: draw a textured quad |  |  | a `cUIPrimWork` on list 0x67 | replaced |
| `0x00A4ED40` | loading screen: draw |  |  | the loading picture by kind, scaled to the screen, its fade | replaced |
| `0x00A4F560` | main loop: run the game jobs |  |  | the two job threads, pad and UI updates when running, clear on pause | documented |
| `0x00A4F9B0` | free list reset (16-byte) |  |  |  | middleware |
| `0x00A4FA60` | free list reset (16-byte, 2) |  |  |  | middleware |
| `0x00A50660` | frame: loading picture or UI |  |  |  | documented |
| `0x00A50830` | texture streaming: release |  |  |  | replaced |
| `0x00A50920` | free list allocate (A) |  |  |  | middleware |
| `0x00A50A50` | free list allocate (B) |  |  |  | middleware |
| `0x00A51080` | frame: apply graphic option changes |  |  | resolution / quality changes, screenshot copy, then the frame's render passes | replaced |
| `0x00A514E0` | texture streaming: init |  |  |  | replaced |
| `0x00A51540` | texture streaming: collect used textures |  |  | from visible models' material slots | replaced |
| `0x00A517B0` | texture streaming: state machine |  |  | load the HD versions of used textures, swap, unload unused | replaced |
| `0x00A51A90` | string table: clear |  |  |  | middleware |
| `0x00A52510` | main loop |  |  | each frame: time scale, pad, objects / jobs (`0x00A4F560`), render, the sound manager, present; exits on quit | documented |
| `0x00A52AD0` | main cleanup |  |  | shuts down every system (`--- MAIN CLEANUP END ---`) | documented |
| `0x00A52F10` | startup |  |  | GameData path from the exe, `GraphicOption`, memory, file system, flags, job threads, graphics at the chosen resolution and quality, sound, input, the `GameTask` | documented |
| `0x00A53360` | WinMain body |  |  | startup, main loop, cleanup, restart if asked | documented |
| `0x00A54A60` | Bezier path: segment index valid |  |  |  | documented |
| `0x00A54AE0` | BXM: first child |  |  |  | middleware |
| `0x00A54B20` | apply to the work at `+0xB0` |  |  | wrapper | middleware |
| `0x00A56440` | path segment array: allocate (0x20) |  |  |  | middleware |
| `0x00A564D0` | path segment array: resize |  |  |  | middleware |
| `0x00A56BB0` | 12-word copy (Bezier control points) |  |  |  | middleware |
| `0x00A56C00` | cubic Bezier: point at t |  |  | B(t) = (1−t)³P0 + 3t(1−t)²P1 + 3t²(1−t)P2 + t³P3 | translated |
| `0x00A572F0` | cubic Bezier: derivative at t |  |  |  | translated |
| `0x00A57720` | cubic Bezier: arc length |  |  | Simpson's rule over an even number of steps | translated |
| `0x00A57A00` | cubic Bezier: parameter at a distance |  |  | marching chords from t0 | translated |
| `0x00A581B0` | Bezier path: point at a distance |  |  | through the segments by length, in the parent bone's frame | translated |
| `0x00A585A0` | Bezier path: tangent at a distance |  |  |  | documented |
| `0x00A5C570` | event light queue: add / replace |  |  | 5 slots; forwarded in events | documented |
| `0x00A5DC60` | Bezier path: free |  |  |  | documented |
| `0x00A5DCC0` | Bezier path: read from BXM |  |  | points (3 per segment + 1), segment bounds and lengths, `PARENTINFO` (`ParentId`, `PartsNo`, `HashNo`) | documented |
| `0x00A5E090` | Bezier path: copy from a point list |  |  |  | translated |
| `0x00A603A0` | Bezier path constructor |  |  |  | documented |
| `0x00A60400` | Bezier path destructor |  |  |  | documented |
| `0x00A69130` | serialise a float by name |  |  |  | middleware |
| `0x00A692D0` | serialise a vector (x, y, z) |  |  |  | middleware |
| `0x00A6A060` | serialise a vector field |  |  |  | middleware |
| `0x00A6AD30` | ShapeBase destructor (A) |  |  |  | replaced |
| `0x00A6ADA0` | ShapeBase destructor (B) |  |  |  | replaced |
| `0x00A6AE10` | ShapeBase destructor (C) |  |  |  | replaced |
| `0x00A6AE30` | ShapeBase destructor (D) |  |  |  | replaced |
| `0x00A6AE60` | shape: set its Havok shape |  |  |  | replaced |
| `0x00A6AE80` | shape: release its Havok shape |  |  |  | replaced |
| `0x00A6B000` | ShapeBase constructor |  |  | kind, a unique id, identity frame | replaced |
| `0x00A6B210` | ShapeSphere constructor |  |  | radius 0.5 | replaced |
| `0x00A6B3C0` | ShapeCylinder constructor |  |  | radius 0.5, height 1 | replaced |
| `0x00A6B620` | shape: set the two end points |  |  |  | replaced |
| `0x00A6B690` | ShapeCapsule constructor |  |  | radius 0.5, height 1 | replaced |
| `0x00A6B870` | ShapeBox constructor |  |  | size 1 | replaced |
| `0x00A6B960` | ShapeMesh constructor |  |  |  | replaced |
| `0x00A6B9A0` | ShapeMesh destructor |  |  |  | replaced |
| `0x00A6C680` | shape: serialise the base |  |  |  | replaced |
| `0x00A6C720` | ShapeSphere: serialise |  |  | `radius` | replaced |
| `0x00A6C790` | ShapeCylinder: serialise |  |  | `baseOffset`, `baseRotation`, `radius`, `height` | replaced |
| `0x00A6C870` | ShapeCapsule: serialise |  |  | same fields | replaced |
| `0x00A6CBC0` | debug: draw a Havok shape |  |  | convex hulls / meshes as triangles, lists recursively | replaced |
| `0x00A6DD90` | empty |  |  |  | documented |
| `0x00A7C740` | object: set `+0xE0` |  |  |  | documented |
| `0x00A7C7E0` | object: alive |  |  | `+0x28` bits 0..1 clear | documented |
| `0x00A7C7F0` | object: its handle |  |  | `+0x2C` | documented |
| `0x00A7C800` | object: its model |  |  | `+0x3C` | documented |
| `0x00A7C810` | object: create its motion work (0x344) |  |  |  | documented |
| `0x00A7C890` | object: its motion work |  |  |  | documented |
| `0x00A7C8A0` | object: `+0x48` |  |  |  | documented |
| `0x00A7C8B0` | object: position |  |  | the model's `+0x50`, else zero | documented |
| `0x00A7C8D0` | object: scale |  |  | `+0x90` | documented |
| `0x00A7C8F0` | object: rotation |  |  | `+0x70` | documented |
| `0x00A7C910` | empty |  |  |  | documented |
| `0x00A7C930` | handle: clear |  |  |  | middleware |
| `0x00A7C940` | handle: copy |  |  |  | middleware |
| `0x00A7C950` | handle: clear (2) |  |  |  | middleware |
| `0x00A7C960` | handle: copy (2) |  |  |  | middleware |
| `0x00A7C970` | handle: of an object |  |  |  | middleware |
| `0x00A7C990` | handles equal |  |  |  | middleware |
| `0x00A7C9B0` | handles differ |  |  |  | middleware |
| `0x00A7CA20` | object: `+0x38` |  |  |  | documented |
| `0x00A7CA30` | object: `+0xE0` field |  |  |  | documented |
| `0x00A7CE60` | object: free its motion work |  |  |  | documented |
| `0x00A7CE90` | object: set position |  |  |  | documented |
| `0x00A7CEC0` | object: move by |  |  |  | documented |
| `0x00A7CF00` | object: set scale |  |  |  | documented |
| `0x00A7CF90` | object: set rotation |  |  | also the motion work's yaw | documented |
| `0x00A7D000` | object manager: register |  |  | filters debug / excluded classes by name (`em` ids, `db`, `bm` ids …), then notifies the listeners (kind 0xD) | documented |
| `0x00A7F290` | handle: of an object (2) |  |  |  | middleware |
| `0x00A7F2B0` | object manager: free the list buffer |  |  |  | documented |
| `0x00A7F3B0` | object manager: queue an object |  |  | logs when full | documented |
| `0x00A7F440` | object list: call on objects of an id |  |  |  | documented |
| `0x00A7F600` | object list: first of an id |  |  |  | documented |
| `0x00A7F660` | object list: first of an id within a distance |  |  |  | documented |
| `0x00A7F7B0` | object list: nearest of an id |  |  | within 10,000 m | documented |

### Battle areas: the battle region manager and its trigger actions (0x00401470..0x00C80C80)
The phase triggers' `BattleAreaOn` / `BattleAreaOff` (`cActBattleAreaOn` / `Off`, kinds 0x8D / 0x8E of the action factory `0x00C99A70`) call the battle region manager (`BattleRegionManagerImplement`, `DAT_01B34B00`, created by `0x00402550`). An area's electromagnetic barrier is the room collision bodies whose names hold `_BA%03d` or `_ba%03d` (R-00: `ra03_bar_ATARI_COL._BA001`), switched through the room manager (`0x01BEA104` vt +0x44, `0x009357C0` → the bodies' vt +0xE0). Off keeps the bodies for 1.2 s. Ported in `radio/mod.rs` (`Out::BattleArea`) and `CollisionWorld::battle_area`.

| Address | Name | Bytes | Owner (vtable slot) | What it does | Status |
|---|---|---|---|---|---|
| `0x00401470` | battle region: area on? |  |  | true when a room body named `_BA%03d` / `_ba%03d` exists in an enabled state (`0x01BEA104` vt +0x50) | translated |
| `0x00401980` | battle region: update |  |  | each unit's timer −= frame time; at ≤ 0 the area's `_BA%03d` / `_ba%03d` bodies switched off and the unit removed | translated |
| `0x00401DE0` | battle region: area on |  |  | unless already on: the area's bodies on, effect request `0x5F` + 5 × area started on the manager | partial |
| `0x00401EB0` | battle region: area off |  |  | when on: effect `0x5F` + 5 × area stopped, `0x60` + 5 × area started, a unit (area, 1.2 s) queued | partial |
| `0x00402440` | battle region manager: constructor |  |  | vtable, the unit array (0x20) | documented |
| `0x00402550` | battle region manager: create |  |  | 0xC0 bytes into `DAT_01B34B00` | documented |
| `0x00C80C40` | cActBattleAreaOn: run |  |  | the region manager's vt +4 with the action's area | translated |
| `0x00C80C80` | cActBattleAreaOff: run |  |  | the region manager's vt +8 with the action's area | translated |

## Room collision load toggles (chase window wall)

- `0x00936100` loads the stage col; after `0x00935B70` and `0x00935E60` it runs
  `0x00935480` once per room col file.
- `0x00935480` calls the col object's vfunc `+0xE0` = `0x008ED540(enable, pattern,
  firstOnly, mode)` three times, all with enable 0: `("bar_", firstOnly 1, mode 0)`,
  `("_BA", 0, 1)`, `("_ba", 0, 1)`. So the first `bar_` body of every room col and every
  `_BA<digit>` / `_ba<digit>` body start switched off.
- Matchers: mode 0 `0x00916410` (substring), mode 1 `0x00912B70` (substring whose next
  character is a digit; only strstr's first hit is checked). Off `0x00916370` sets the
  body's filter layer to 31; on `0x0091A8B0` restores the saved layer.
- `0x009357C0` is the script wrapper (table `0x016A3D40..0x016A3DB0`) that toggles bodies
  by name later (battle areas on/off).
- R-00 effect: `ra1a_1_col` `ra1a_barrier_COL.bar_02` (the invisible wall at the high
  broken window over the chase street) and `ra04_2_col` `ra04_bar_ATARI_COL._BA002` start
  off. Port: `CollisionWorld::room_col_toggles` / `toggle_by_name` (collision.rs).


### Em0030 async casts, SetInfo record, groups (batch 14)

- `0x0090FB00` queues a sphere-cast work into the caller's slot (record: `+0` slot, `+4` work argument, `+0x10` start, `+0x20` path, `+0x30` radius (> 0 or nothing), `+0x34` filter, `+0x38` mask, `+0x3C` kind, `+0x44` name); the manager's update `0x00907360` runs the works after the game tasks; `0x00907640` answers 1 (and the hit record) when the slot's linear-cast work (kind 4) has a hit. Requests made in the object update are answered on the next frame (`enemy/em0030/probes.rs`).
- The Gekko's per-frame pre-update `0x00B6FC90` runs the space sweep `0x00B6F9B0` (frame time `+0x910` from `0x00B741F0`) and the wall check `0x00B6F890` every frame; the free flags `+0x1810` / `+0x1820` / `+0x1824` feed the turn think `0x00B737E0`.
- `0x00CA1790` reads one `SetInfo` into a record (offsets in `enemy/set.rs`); enemies keep it at `+0xAB0`. Its PathNo default is 0 (the port keeps -1; open).
- `0x00A93090` / `0x00A930C0` change / restore `+0x604`, the per-state update-list bucket (`obj_base_aa::ObjList`), through the queue `0x00A8F590`; the queue's consumer and an object's starting bucket (class id, `0x00A98940`) are not traced. The frame time is the time-group channel (`0x00E087F0`; enemies channel 2 = the world rate) times the object's own factor (hit stop, `0x00E04A00`).
- `0x00A8D280` stores `0x00A4AED0(5)` at `+0x760`: an interlocked counter (`+0xD8` of the manager, wraps to 0x10 past 0xFFFFFFFE) advanced by 5, not a time-group value.

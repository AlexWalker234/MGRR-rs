// Vertex stage of the approximation shaders: mgrr-render's model.wgsl
// `vs_main` on Bevy's mesh bindings, so the interpolated normal / tangent
// are the viewer's. Unlike Bevy's mesh.wesl:
//  * skinned normals use the blended skin matrix itself (the viewer's
//    palette blend), not its inverse transpose;
//  * normals and tangents are not normalised per vertex (the pixel shader
//    normalises after interpolation).
// The joints already include the object transform (anim.rs), so the blended
// joint matrix is the viewer's `object · palette`.

import bevy_pbr::render::{
    mesh_functions,
    skinning,
    mesh_bindings::mesh,
    forward_io::{Vertex, VertexOutput, decompress_vertex},
    view_transformations::position_world_to_clip,
};
import bevy_render::maths::mat2x4_f32_to_mat3x3_unpack;

@vertex
fn vertex(vertex_in: Vertex) -> VertexOutput {
    var out: VertexOutput;
    let instance = vertex_in.instance_index;
    let v = decompress_vertex(vertex_in, instance);
    var world_from_local = mesh_functions::get_world_from_local(instance);
    // Object normal matrix: the inverse transpose (viewer `Object::normal`).
    var normal_from_local = mat2x4_f32_to_mat3x3_unpack(
        mesh[instance].local_from_world_transpose_a,
        mesh[instance].local_from_world_transpose_b,
    );
@if(SKINNED) {
    world_from_local = skinning::skin_model(v.joint_indices, v.joint_weights, instance);
    normal_from_local = mat3x3<f32>(world_from_local[0].xyz, world_from_local[1].xyz, world_from_local[2].xyz);
}
    out.world_position = world_from_local * vec4<f32>(v.position, 1.0);
    out.position = position_world_to_clip(out.world_position.xyz);
@if(VERTEX_NORMALS)
    out.world_normal = normal_from_local * v.normal;
@if(VERTEX_UVS_A)
    out.uv = v.uv;
@if(VERTEX_UVS_B)
    out.uv_b = v.uv_b;
@if(VERTEX_TANGENTS) {
    let w3 = mat3x3<f32>(world_from_local[0].xyz, world_from_local[1].xyz, world_from_local[2].xyz);
    // A mirroring object transform flips the bitangent.
    out.world_tangent = vec4<f32>(w3 * v.tangent.xyz, v.tangent.w * mesh_functions::sign_determinant_model_3x3m(mesh[instance].flags));
}
@if(VERTEX_COLORS)
    out.color = v.color;
@if(VERTEX_OUTPUT_INSTANCE_INDEX)
    out.instance_index = instance;
    return out;
}

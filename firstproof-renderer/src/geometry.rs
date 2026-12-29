use bytemuck::{Pod, Zeroable};

use crate::RenderGeometry;

/// Single vertex entry matching WGSL `VertexInput` (`position: vec2<f32>, texCoord: vec2<f32>`).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub struct VertexInputRaw {
    pub position: [f32; 2],
    pub tex_coord: [f32; 2],
}

/// 64-byte quad uniform buffer matching WGSL `VertexQuad` at `@group(0) @binding(10)`.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub struct VertexQuadRaw {
    pub vertices: [VertexInputRaw; 4],
}

/// Evaluates the viewport vertex quad on CPU matching Phase 1 `gl_renderer.rs` `VERTEX_BODY`.
///
/// When `is_intermediate` is `true`, geometry is forced to [`RenderGeometry::default()`] so
/// pre-rendered intermediate snapshots are never transformed twice.
pub fn build_vertex_quad(geom: &RenderGeometry, is_intermediate: bool) -> VertexQuadRaw {
    let g = if is_intermediate {
        RenderGeometry::default()
    } else {
        *geom
    };

    const BASE_CORNERS: [([f32; 2], [f32; 2]); 4] = [
        ([-1.0, -1.0], [0.0, 1.0]),
        ([1.0, -1.0], [1.0, 1.0]),
        ([-1.0, 1.0], [0.0, 0.0]),
        ([1.0, 1.0], [1.0, 0.0]),
    ];

    let rot = g.rotation_deg.rem_euclid(360);
    let mut vertices = [VertexInputRaw {
        position: [0.0, 0.0],
        tex_coord: [0.0, 0.0],
    }; 4];

    for (dst, (pos, uv_base)) in vertices.iter_mut().zip(BASE_CORNERS) {
        let px = pos[0] * g.fit_scale[0] * g.zoom_scale + g.pan_offset[0];
        let py = pos[1] * g.fit_scale[1] * g.zoom_scale + g.pan_offset[1];

        let mut u = if g.flip[0] > 0.5 {
            1.0 - uv_base[0]
        } else {
            uv_base[0]
        };
        let mut v = if g.flip[1] > 0.5 {
            1.0 - uv_base[1]
        } else {
            uv_base[1]
        };

        (u, v) = match rot {
            90 => (v, 1.0 - u),
            180 => (1.0 - u, 1.0 - v),
            270 => (1.0 - v, u),
            _ => (u, v),
        };

        *dst = VertexInputRaw {
            position: [px, py],
            tex_coord: [u, v],
        };
    }

    VertexQuadRaw { vertices }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vertex_quad_layout_is_64_bytes() {
        assert_eq!(std::mem::size_of::<VertexInputRaw>(), 16);
        assert_eq!(std::mem::size_of::<VertexQuadRaw>(), 64);
    }

    #[test]
    fn identity_quad_maps_top_down_uvs_to_ndc() {
        let q = build_vertex_quad(&RenderGeometry::default(), false);
        assert_eq!(q.vertices[0].position, [-1.0, -1.0]);
        assert_eq!(q.vertices[0].tex_coord, [0.0, 1.0]);
        assert_eq!(q.vertices[1].position, [1.0, -1.0]);
        assert_eq!(q.vertices[1].tex_coord, [1.0, 1.0]);
        assert_eq!(q.vertices[2].position, [-1.0, 1.0]);
        assert_eq!(q.vertices[2].tex_coord, [0.0, 0.0]);
        assert_eq!(q.vertices[3].position, [1.0, 1.0]);
        assert_eq!(q.vertices[3].tex_coord, [1.0, 0.0]);
    }

    #[test]
    fn fit_zoom_and_pan_transform_positions() {
        let geom = RenderGeometry {
            fit_scale: [0.5, 0.8],
            zoom_scale: 2.0,
            pan_offset: [0.25, -0.1],
            flip: [0.0, 0.0],
            rotation_deg: 0,
        };
        let q = build_vertex_quad(&geom, false);
        assert_eq!(q.vertices[0].position, [-0.75, -1.7]);
        assert_eq!(q.vertices[3].position, [1.25, 1.5]);
    }

    #[test]
    fn flips_and_rotations_match_gl_vertex_body() {
        let flipped = RenderGeometry {
            flip: [1.0, 1.0],
            ..RenderGeometry::default()
        };
        let qf = build_vertex_quad(&flipped, false);
        assert_eq!(qf.vertices[0].tex_coord, [1.0, 0.0]);
        assert_eq!(qf.vertices[3].tex_coord, [0.0, 1.0]);

        let rot90 = RenderGeometry {
            rotation_deg: 90,
            ..RenderGeometry::default()
        };
        assert_eq!(build_vertex_quad(&rot90, false).vertices[0].tex_coord, [1.0, 1.0]);
        assert_eq!(build_vertex_quad(&rot90, false).vertices[2].tex_coord, [0.0, 1.0]);

        let rot180 = RenderGeometry {
            rotation_deg: 180,
            ..RenderGeometry::default()
        };
        assert_eq!(build_vertex_quad(&rot180, false).vertices[0].tex_coord, [1.0, 0.0]);

        let rot270 = RenderGeometry {
            rotation_deg: 270,
            ..RenderGeometry::default()
        };
        let rot_neg90 = RenderGeometry {
            rotation_deg: -90,
            ..RenderGeometry::default()
        };
        assert_eq!(
            build_vertex_quad(&rot270, false),
            build_vertex_quad(&rot_neg90, false)
        );
        assert_eq!(build_vertex_quad(&rot270, false).vertices[0].tex_coord, [0.0, 0.0]);
    }

    #[test]
    fn intermediate_bypass_forces_identity_geometry() {
        let non_identity = RenderGeometry {
            fit_scale: [0.4, 0.6],
            zoom_scale: 3.0,
            pan_offset: [0.5, -0.5],
            flip: [1.0, 1.0],
            rotation_deg: 90,
        };
        assert_eq!(
            build_vertex_quad(&non_identity, true),
            build_vertex_quad(&RenderGeometry::default(), false)
        );
    }
}

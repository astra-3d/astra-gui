// Instanced shapes in one pipeline: rounded rectangles with borders, their soft shadows,
// and glyphs from the atlas, each limited by one rounded clip. One instance draws one
// shape or glyph as a quad, so paint order is instance order.
//
// Coordinates are physical pixels with the origin at the top-left. Colours arrive
// premultiplied (except gradient stops) and sRGB-encoded; the target is a non-sRGB format, so blending happens in
// sRGB-encoded space (see the colour notes in astra-core).

struct Globals {
    viewport: vec2<f32>,
    _pad: vec2<f32>,
}

@group(0) @binding(0) var<uniform> globals: Globals;
// Glyph coverage, one byte per texel.
@group(0) @binding(1) var atlas: texture_2d<f32>;
@group(0) @binding(2) var color_atlas: texture_2d<f32>;

const KIND_SHADOW: f32 = 1.0;
const KIND_GLYPH: f32 = 2.0;
const KIND_LINE: f32 = 3.0;
const KIND_GRADIENT: f32 = 4.0;
const KIND_LAYER: f32 = 5.0;

// Must match `Instance` in prepare.rs.
struct InstanceIn {
    @location(0) bounds: vec4<f32>,
    @location(1) shape: vec4<f32>,
    @location(2) radii: vec4<f32>,
    @location(3) fill: vec4<f32>,
    @location(4) border_color: vec4<f32>,
    @location(5) params: vec4<f32>,
    @location(6) clip: vec4<f32>,
    @location(7) clip_radii: vec4<f32>,
}

struct VsOut {
    @builtin(position) position: vec4<f32>,
    @location(0) pixel: vec2<f32>,
    @location(1) @interpolate(flat) shape: vec4<f32>,
    @location(2) @interpolate(flat) radii: vec4<f32>,
    @location(3) @interpolate(flat) fill: vec4<f32>,
    @location(4) @interpolate(flat) border_color: vec4<f32>,
    @location(5) @interpolate(flat) params: vec4<f32>,
    @location(6) @interpolate(flat) clip: vec4<f32>,
    @location(7) @interpolate(flat) clip_radii: vec4<f32>,
}

@vertex
fn vs_main(@builtin(vertex_index) vertex: u32, inst: InstanceIn) -> VsOut {
    // Triangle strip corners: (0,0) (1,0) (0,1) (1,1).
    let corner = vec2<f32>(f32(vertex & 1u), f32((vertex >> 1u) & 1u));
    let pixel = mix(inst.bounds.xy, inst.bounds.zw, corner);
    let ndc = vec2<f32>(
        pixel.x / globals.viewport.x * 2.0 - 1.0,
        1.0 - pixel.y / globals.viewport.y * 2.0,
    );

    var out: VsOut;
    out.position = vec4<f32>(ndc, 0.0, 1.0);
    out.pixel = pixel;
    out.shape = inst.shape;
    out.radii = inst.radii;
    out.fill = inst.fill;
    out.border_color = inst.border_color;
    out.params = inst.params;
    out.clip = inst.clip;
    out.clip_radii = inst.clip_radii;
    return out;
}

// Signed distance from `p` to the edge of the rectangle `rect` (x0, y0, x1, y1) with
// per-corner radii (top-left, top-right, bottom-right, bottom-left). Negative inside.
fn rounded_rect_distance(p: vec2<f32>, rect: vec4<f32>, radii: vec4<f32>) -> f32 {
    let center = (rect.xy + rect.zw) * 0.5;
    let half_size = (rect.zw - rect.xy) * 0.5;
    let d = p - center;
    // Pick the radius of the quadrant `p` is in. y grows downwards.
    let top = select(radii.x, radii.y, d.x > 0.0);
    let bottom = select(radii.w, radii.z, d.x > 0.0);
    let r = select(bottom, top, d.y < 0.0);
    let q = abs(d) - half_size + vec2<f32>(r);
    return min(max(q.x, q.y), 0.0) + length(max(q, vec2<f32>(0.0))) - r;
}

// Distance from `p` to the segment from `a` to `b`.
fn segment_distance(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>) -> f32 {
    let ab = b - a;
    let t = clamp(dot(p - a, ab) / max(dot(ab, ab), 1e-6), 0.0, 1.0);
    return length(p - a - ab * t);
}

// Error function, Abramowitz and Stegun formula 7.1.26 (absolute error below 1.5e-7).
fn erf(x: f32) -> f32 {
    let a = abs(x);
    let t = 1.0 / (1.0 + 0.3275911 * a);
    let poly = t * (0.254829592 + t * (-0.284496736 + t * (1.421413741
        + t * (-1.453152027 + t * 1.061405429))));
    return sign(x) * (1.0 - poly * exp(-a * a));
}

// Coverage of a pixel centred at signed distance `d` from an edge: a one-pixel-wide
// linear ramp centred on the edge.
fn coverage(d: f32) -> f32 {
    return clamp(0.5 - d, 0.0, 1.0);
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let kind = in.params.z;

    var color: vec4<f32>;
    if kind > KIND_LAYER - 0.5 {
        // A layer draw temporarily binds its RGBA view in the colour atlas slot.
        let uv = (in.pixel - in.shape.xy) / (in.shape.zw - in.shape.xy);
        let size = textureDimensions(color_atlas);
        if in.params.w > 0.5 {
            // A bitmap keeps its own size, so blend the four texels around the pixel.
            let last = vec2<i32>(size) - vec2<i32>(1);
            let at = uv * vec2<f32>(size) - vec2<f32>(0.5);
            let base = vec2<i32>(floor(at));
            let part = at - floor(at);
            let a = textureLoad(color_atlas, clamp(base, vec2<i32>(0), last), 0);
            let b = textureLoad(color_atlas, clamp(base + vec2<i32>(1, 0), vec2<i32>(0), last), 0);
            let c = textureLoad(color_atlas, clamp(base + vec2<i32>(0, 1), vec2<i32>(0), last), 0);
            let d = textureLoad(color_atlas, clamp(base + vec2<i32>(1, 1), vec2<i32>(0), last), 0);
            color = mix(mix(a, b, part.x), mix(c, d, part.x), part.y);
        } else {
            let texel = min(vec2<u32>(uv * vec2<f32>(size)), size - vec2<u32>(1u));
            color = textureLoad(color_atlas, vec2<i32>(texel), 0);
        }
    } else if kind > KIND_GRADIENT - 0.5 {
        // Normalise in the original shape, even when only part of the quad is visible.
        let uv = (in.pixel - in.shape.xy) / (in.shape.zw - in.shape.xy);
        let t = select(uv.x, uv.y, in.params.w > 0.5);
        let stop = clamp(mix(in.fill, in.border_color, t), vec4<f32>(0.0), vec4<f32>(1.0));
        color = vec4<f32>(stop.rgb * stop.a, stop.a);
    } else if kind > KIND_LINE - 0.5 {
        let d = segment_distance(in.pixel, in.shape.xy, in.shape.zw) - in.params.x;
        color = in.fill * coverage(d);
    } else if kind > KIND_GLYPH - 0.5 {
        // Glyph: quads sit on whole pixels, so each pixel maps to exactly one texel and no
        // filtering is needed. `shape.xy` is the offset from pixel to texel.
        // Upward text runs along -y: its texel columns follow the pixel's distance up.
        let along = select(in.pixel, vec2<f32>(-in.pixel.y, in.pixel.x), in.params.y > 0.5);
        let texel = vec2<i32>(floor(along + in.shape.xy));
        if in.params.w > 0.5 {
            color = textureLoad(color_atlas, texel, 0) * in.fill.a;
        } else {
            color = in.fill * textureLoad(atlas, texel, 0).r;
        }
    } else if kind > KIND_SHADOW - 0.5 {
        // Shadow: the shape's coverage blurred by a Gaussian, approximated by applying the
        // Gaussian's cumulative distribution to the signed distance. Exact for straight
        // edges; slightly soft at corners, which is not visible at shadow opacities.
        let d = rounded_rect_distance(in.pixel, in.shape, in.radii);
        let sigma = max(in.params.y, 0.25);
        let alpha = 0.5 - 0.5 * erf(d / (sigma * 1.4142135));
        color = in.fill * alpha;
    } else {
        let d = rounded_rect_distance(in.pixel, in.shape, in.radii);
        let outer = coverage(d);
        let border_width = in.params.x;
        if border_width > 0.0 {
            // The inner edge is the outer edge moved inward by the border width, which
            // keeps the inner corners concentric with the outer ones.
            let inner = coverage(d + border_width);
            color = in.border_color * (outer - inner) + in.fill * inner;
        } else {
            color = in.fill * outer;
        }
    }

    let clip_d = rounded_rect_distance(in.pixel, in.clip, in.clip_radii);
    return color * coverage(clip_d);
}

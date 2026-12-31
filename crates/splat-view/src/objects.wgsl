// Solid things among the splats, the sky behind them and the light over them.

struct Globals {
    view_proj: mat4x4<f32>,
    back: mat4x4<f32>,
    eye: vec4<f32>,
    top: vec4<f32>,
    bottom: vec4<f32>,
    light: vec4<f32>,
    // seconds, sky (0 none, 1 gradient, 2 panorama), panorama turn in radians, unused
    misc: vec4<f32>,
};

@group(0) @binding(0) var<uniform> g: Globals;
@group(1) @binding(0) var image: texture_2d<f32>;
@group(1) @binding(1) var smooth_sampler: sampler;

const PI: f32 = 3.14159265;

struct VertexIn {
    @location(0) pos: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) color: vec4<f32>,
    @location(4) m0: vec4<f32>,
    @location(5) m1: vec4<f32>,
    @location(6) m2: vec4<f32>,
    @location(7) m3: vec4<f32>,
    @location(8) tint: vec4<f32>,
    @location(9) style: vec4<f32>,
};

struct Between {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) color: vec4<f32>,
    @location(4) @interpolate(flat) style: f32,
};

@vertex
fn object_vertex(in: VertexIn) -> Between {
    let place = mat4x4<f32>(in.m0, in.m1, in.m2, in.m3);
    let world = place * vec4<f32>(in.pos, 1.0);
    var out: Between;
    out.clip = g.view_proj * world;
    out.world = world.xyz;
    out.normal = (place * vec4<f32>(in.normal, 0.0)).xyz;
    out.uv = in.uv;
    out.color = in.color * in.tint;
    out.style = in.style.x;
    return out;
}

fn swirl(uv: vec2<f32>, tint: vec3<f32>) -> vec3<f32> {
    let p = uv * 2.0 - 1.0;
    let r = length(p);
    let turn = atan2(p.y, p.x) + r * 5.0 - g.misc.x * 1.2;
    let arms = 0.5 + 0.5 * sin(turn * 3.0);
    let core = 1.0 - smoothstep(0.0, 0.55, r);
    return tint * (0.25 + 0.6 * arms * (1.0 - 0.5 * r)) + vec3<f32>(core * 0.7);
}

@fragment
fn object_fragment(in: Between) -> @location(0) vec4<f32> {
    let texel = textureSample(image, smooth_sampler, in.uv);
    let base = texel * in.color;
    if in.style > 2.5 {
        // Glow: a soft round dot.
        let d = length(in.uv * 2.0 - 1.0);
        return vec4<f32>(base.rgb, base.a * (1.0 - smoothstep(0.2, 1.0, d)));
    }
    if in.style > 1.5 {
        return vec4<f32>(swirl(in.uv, in.color.rgb), 1.0);
    }
    if base.a < 0.5 {
        discard;
    }
    if in.style > 0.5 {
        return vec4<f32>(base.rgb, 1.0);
    }
    let n = normalize(in.normal);
    let to_eye = normalize(g.eye.xyz - in.world);
    let shade = 0.5 + 0.25 * max(n.y, 0.0) + 0.3 * abs(dot(n, to_eye));
    return vec4<f32>(base.rgb * min(shade, 1.0), 1.0);
}

struct Screen {
    @builtin(position) clip: vec4<f32>,
    @location(0) at: vec2<f32>,
};

@vertex
fn screen_vertex(@builtin(vertex_index) i: u32) -> Screen {
    let p = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u)) * 2.0 - 1.0;
    var out: Screen;
    out.clip = vec4<f32>(p, 1.0, 1.0);
    out.at = p;
    return out;
}

@fragment
fn sky_fragment(in: Screen) -> @location(0) vec4<f32> {
    let far = g.back * vec4<f32>(in.at, 1.0, 1.0);
    let seen = normalize(far.xyz / far.w - g.eye.xyz);
    if g.misc.y < 1.5 {
        let t = smoothstep(-0.2, 0.6, seen.y);
        return vec4<f32>(mix(g.bottom.rgb, g.top.rgb, t), 1.0);
    }
    // The viewer frame is the stage frame turned half way round the vertical.
    let u = (atan2(-seen.x, seen.z) + g.misc.z) / (2.0 * PI) + 0.5;
    let v = acos(clamp(seen.y, -1.0, 1.0)) / PI;
    return vec4<f32>(textureSampleLevel(image, smooth_sampler, vec2<f32>(fract(u), v), 0.0).rgb, 1.0);
}

@fragment
fn light_fragment(in: Screen) -> @location(0) vec4<f32> {
    return vec4<f32>(g.light.rgb, 1.0);
}

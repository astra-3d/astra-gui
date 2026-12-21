struct Parameters {
    screen: vec4f,
    camera: vec4f,
    surface: vec4f,
    background: vec4f,
    grid: vec4f,
}
@group(0) @binding(0) var<uniform> u: Parameters;
struct Varying {
    @builtin(position) clip: vec4f,
    @location(0) world: vec3f,
    @location(1) normal: vec3f,
    @location(2) info: vec3f,
}

@vertex
fn vertex(@location(0) pos: vec4f, @location(1) slope: vec4f) -> Varying {
    let cam = u.camera;
    let height = u.surface.z;
    let altitude = mix(max(pos.z, u.surface.x) - 0.4, -0.45, slope.w);
    let y = altitude * height - 0.045*slope.w;
    let x = dot(pos.xy, cam.xy);
    let z = dot(pos.xy, vec2f(-cam.y, cam.x));
    let projected = vec2f(x, cam.z*y - cam.w*z);
    let depth = select(0.5 - (cam.z*z + cam.w*y)*0.24, 0.99, pos.w > 1.5);
    var out: Varying;
    out.clip = vec4f(projected * u.screen.xy + u.screen.zw, depth, 1.);
    out.world = vec3f(pos.x,y,pos.y);
    out.normal = select(vec3f(-slope.x*height,1.,-slope.y*height),vec3f(slope.x,0.,slope.y),pos.w>0.5);
    out.info = vec3f(pos.z,slope.z,pos.w);
    return out;
}

fn hash(v:vec2f)->f32{
    let q = fract(vec3f(v.xyx)*0.1031);
    let r = q + dot(q,q.yzx+33.33);
    return fract((r.x+r.y)*r.z);
}

@fragment
fn fragment(v: Varying) -> @location(0) vec4f {
    let pt = v.world.xz;
    let h = v.info.x;
    let level = u.surface.x;
    let pitch = max(0.001,u.surface.y);
    let contour = h/pitch;
    let thickness = max(fwidth(contour),0.0001);
    let grid = pt*8.;
    let delta = abs(fract(grid+0.5)-0.5)/max(fwidth(grid),vec2f(0.001));
    let n = normalize(v.normal);
    let light = normalize(vec3f(sin(u.surface.w),0.86,cos(u.surface.w)));
    let sun = max(dot(n,light),0.);
    if v.info.z>1.5 {
        let radius = length(pt);
        let outside = max(abs(pt+vec2f(-0.04,0.04))-vec2f(1.),vec2f(0.));
        let shadow = exp(-length(outside)*12.);
        let line = 1.-smoothstep(0.,0.85,min(delta.x,delta.y));
        let bg = mix(u.background.rgb,u.grid.rgb,line*0.65*(1.-smoothstep(1.25,3.5,radius)));
        return vec4f(bg*(1.-0.42*shadow),1.);
    }
    let grain = hash(floor(pt*480.));
    let strata = sin((v.world.y+0.01*sin(pt.x*9.+pt.y*7.))*125.);
    if v.info.z>0.5 {
        let rock = vec3f(0.19,0.18,0.18)*(0.78+sun*0.75+0.1*strata+grain*0.07);
        let water = v.world.y > (h-0.4)*u.surface.z && h<level;
        return vec4f(select(rock,vec3f(0.06,0.29,0.34),water),1.);
    }
    let slope = 1.-n.y;
    let valley = mix(vec3f(0.09,0.24,0.20),vec3f(0.33,0.53,0.31),smoothstep(0.23,0.55,h));
    let meadow = mix(valley,vec3f(0.70,0.59,0.34),smoothstep(0.55,0.68,h));
    let granite = mix(vec3f(0.33,0.30,0.29),vec3f(0.67,0.61,0.53),h);
    var land = mix(meadow,granite,smoothstep(0.555,0.745,h+slope*0.25));
    let ice = smoothstep(0.655,0.73,h-slope*0.10+grain*0.02);
    land = mix(land,vec3f(0.95,0.97,1.),ice);
    let shade = vec3f(0.45,0.52,0.62) + sun*vec3f(0.83,0.75,0.63);
    land = land*shade*(1.-v.info.y*3.3)*(0.95+grain*0.1);
    if u.surface.y>0. {
        let edge=1.-smoothstep(0.0,0.95,abs(fract(contour+0.5)-0.5)/thickness);
        land *= 1.-edge*0.48*(1.-smoothstep(0.4,1.,thickness));
    }
    if h < level {
        let bay = mix(vec3f(0.26,0.72,0.68),vec3f(0.03,0.29,0.43),smoothstep(0.,0.15,level-h));
        let ripple = sin(pt.y*270.+sin(pt.x*170.)+sin(pt.x*54.));
        land = bay+(ripple*0.018+grain*0.025)+vec3f(0.32)*(1.-smoothstep(0.,0.009,level-h));
    }
    return vec4f(land,1.);
}

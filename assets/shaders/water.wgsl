#import bevy_pbr::forward_io::VertexOutput
#import bevy_pbr::mesh_view_bindings::{view, globals}

@group(#{MATERIAL_BIND_GROUP}) @binding(0) var<uniform> tint: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(1) var field: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(2) var tile: sampler;

fn sample_field(p: vec2<f32>) -> vec4<f32> {
    return textureSampleLevel(field,tile,p,0.0);
}

fn water_light(h: f32) -> vec3<f32> {
    let deep = vec3(0.014,0.075,0.17);
    let mid = vec3(0.028,0.346,0.548);
    let shallow = vec3(0.12,0.69,0.79);
    return mix(mix(deep,mid,smoothstep(-14.,1.,h)),shallow,smoothstep(0.,14.,h));
}

// Waterline in the swim plane. Keep the wave height independent of camera
// tilt so the crest stays registered with the dolphin's actual crossing.
fn wave(x:f32,t:f32) -> f32 {
    return 0.10*sin(1.16*x+t*1.66)+0.067*sin(x*2.04-t*1.78)+0.028*sin(x*4.61+t*2.3);
}

fn sky_and_sea(plane:vec2<f32>,t:f32,water:vec3<f32>) -> vec3<f32> {
    let x=plane.x;
    let h=plane.y-12.;
    let edge=h-wave(x,t);
    if edge < -1.5 {return water;}
    let uv=vec2(x*0.059+t*0.014,h*0.71);
    let surf=sample_field(uv+0.13*sample_field(uv*0.54).rb);
    let flash=smoothstep(0.49,0.71,surf.r)*0.18+surf.g*0.15;
    var c=mix(water,vec3(0.09,0.64,0.72)+flash,smoothstep(-1.5,0.,edge)*0.72);
    if edge> -0.05 {
        let cloud_uv=plane*vec2(0.010,0.045)+vec2(0.002*t,0.);
        let cloud=sample_field(cloud_uv);
        let wisps=sample_field(cloud_uv*2.1+cloud.rb*0.15);
        let height=max(0.,h-1.42);
        let warm=vec3(1.,0.91,0.74);
        var sky=mix(warm,vec3(0.06,0.40,0.70),smoothstep(-2.,9.,height));
        sky=mix(sky,vec3(1.,0.98,0.91),smoothstep(0.49,0.74,cloud.r*0.75+wisps.r*0.25)*0.83);
        let sun=length(vec2((x+6.+view.world_position.x*(-0.6)),h-6.));
        sky+=vec3(1.,0.83,0.52)*(0.43/(1.+sun*sun*0.44)+0.70*(1.-smoothstep(0.43,0.49,sun)));
        let far_x=x*0.52+0.48*view.world_position.x;
        let coast=sample_field(vec2(far_x*0.019,0.22));
        let detail=sample_field(vec2(far_x*0.11,height*0.09));
        let spine=1.33+max(0.,coast.r-0.37)*4.9+0.42*coast.b+detail.r*0.26;
        sky=mix(sky,vec3(0.42,0.61,0.72),0.59*(1.-smoothstep(spine,spine+0.05,h)));
        let near=sample_field(vec2(far_x*0.023+0.37,0.67));
        let crest=1.28+max(0.,near.r-0.38)*2.6+0.33*near.b+0.15*detail.a;
        sky=mix(sky,vec3(0.23,0.46,0.54)+0.15*detail.r,0.74*(1.-smoothstep(crest,crest+0.028,h)));
        // A compressed scroll of wavelets, with broken reflections beneath the sun.
        let v=clamp((h-wave(x,t)*0.62)/1.45,0.,1.);
        let waveNoise=sample_field(vec2(x*0.061+0.018*t,v*0.6-t*0.08));
        let glint=sample_field(vec2(x*0.098-t*0.039,0.53/(1.18-v)+t*0.084+waveNoise.r*0.16));
        let track=1./(1.+0.46*pow(abs(x+6.-view.world_position.x*0.6),2.));
        let sea=mix(vec3(0.045,0.40,0.57),vec3(0.25,0.6,0.73),v)
            +vec3(0.5,0.77,0.91)*(glint.r-0.43+glint.g*0.19)
            +vec3(1.,0.86,0.62)*track*(0.25+smoothstep(0.42,0.71,glint.b)*0.84);
        c=mix(c,mix(sea,sky,smoothstep(1.36,1.45,h)),smoothstep(-0.05,0.02,edge));
    }
    let crest=1.-smoothstep(0.,0.045+surf.g*0.13,abs(edge));
    return mix(c,vec3(0.87,1.,1.),crest*0.93);
}

// Project the view ray onto the underside of the water. Keep the horizon
// soft so there is no distant polygon edge when the camera rises.
fn ocean(pos: vec3<f32>, t: f32) -> vec3<f32> {
    let eye = view.world_position;
    let ray = (pos-eye)/(eye.z-pos.z);
    let h = eye.y + ray.y*30.;
    let x = eye.x + ray.x*30.;
    let delta = x+12.0;
    let pool = 1./(1.+0.009*delta*delta);
    let path = (delta+0.10*(h-12.))/(1.0+0.058*max(0.,12.-h));
    let bands = sample_field(vec2(path*0.051-t*0.006,h*0.008+t*0.016));
    let threads = sample_field(vec2(path*0.113+t*0.009,h*0.005-t*0.014));
    let shaft = (smoothstep(0.39,0.8,bands.r)*0.23+threads.b*0.09+bands.g*0.105+smoothstep(0.42,0.64,threads.r)*0.071)
        *smoothstep(-6.,13.,h)*pool*(1.-0.54*smoothstep(6.,13.,eye.y));
    var c = water_light(h)*(0.70+0.30*pool) + vec3(0.86,1.,1.)*shaft;
    if h>6.0 {
        // Use a virtual eye below the waves as the real camera crosses the
        // surface. This avoids collapsing the entire reflection to one texel.
        let run = (12.0-min(eye.y,7.0))/max(0.16,ray.y+(eye.y-min(eye.y,7.0))/30.);
        let uv = vec2(eye.x+ray.x*run,eye.z-run)*vec2(0.041,0.058);
        let swell = sample_field(uv*0.5+vec2(t*0.023,0.));
        let a = sample_field(uv+0.24*swell.rb+vec2(-t*0.027,t*0.018));
        let b = sample_field(uv*1.53+0.1*a.br+vec2(t*0.029,0.));
        let reflection = smoothstep(0.47,0.61,a.r*0.61+b.r*0.39);
        let shine = vec3(0.02,0.43,0.62) + pool*vec3(0.24,0.31,0.29)
            + (reflection*0.49 + a.g*0.12 + b.b*0.08)*vec3(1.,0.75,0.65);
        c=mix(c,shine,smoothstep(6.8,12.4,h)*(1.-smoothstep(5.,12.,eye.y)*0.83));
    }
    // Sparse drifting particles are sampled in world space for parallax.
    let mote=sample_field(vec2(x,h-t*0.26)*0.069);
    c+=vec3(0.37,0.66,0.72)*smoothstep(0.951,0.999,mote.a);
    let plane=(eye+ray*eye.z).xy;
    c=mix(c,water_light(plane.y)*vec3(0.65,0.89,0.93),0.44*smoothstep(7.,12.,eye.y));
    return sky_and_sea(plane,t,c);
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let p=in.world_position.xyz;
    let t=globals.time;
    var c:vec3<f32>;
    if tint.w < -1.5 {
        let uv=(p.xy-vec2(27.,-0.8))/2.45;
        let r=length(uv);
        let angle=atan2(uv.y,uv.x);
        let swirl=sample_field(vec2(angle*0.31831-r*0.6+t*0.05,r-t*0.11));
        let ring=1./(1.+850.*(r-0.93)*(r-0.93));
        c=vec3(0.04,0.52,0.76)+vec3(0.77,0.68,0.44)*(swirl.g*0.23+swirl.r*0.39+ring+0.84*(1.-r));
    } else if tint.w < 0.0 {
        c=ocean(p,t);
    } else {
        let normal=normalize(in.world_normal);
        let uv=vec2(p.x+0.47*p.z,p.y-0.81*p.z);
        let broad=sample_field(uv*0.18);
        let fine=sample_field(uv*0.68+broad.rb*0.084);
        let n=normalize(normal+vec3(fine.r-0.5,broad.b-0.5,fine.b-0.5)*0.28);
        let grain=(broad.r-0.5)*0.54+(fine.r-0.5)*0.30+(fine.b-0.5)*0.24;
        let diffuse=dot(n,normalize(vec3(-0.5,0.85,0.34)));
        let rim=1.-abs(dot(n,normalize(view.world_position-p)));
        let exposure=smoothstep(-17.,10.,p.y);
        let sun=0.56+0.14*exposure+0.52*diffuse+0.20*rim*rim;
        let moss=smoothstep(0.49,0.72,broad.r+0.23*(fine.b-0.5));
        c=tint.rgb*(sun+grain)+vec3(0.054,0.054,-0.02)*moss;
#ifdef VERTEX_COLORS
        c *= in.color.rgb;
#endif
        let light = smoothstep(0.10,0.95,n.y);
        let a=sample_field(uv*0.092+vec2(t*0.015,-t*0.022));
        let b=sample_field(uv*0.162+vec2(-t*0.018,t*0.011)+0.09*a.rb);
        let ripple=(0.04+0.38*a.g+0.15*b.g)*(0.47+0.83*exposure);
        c+=vec3(0.72,0.91,0.86)*ripple*(light+0.11*max(0.,n.z));
        c+=vec3(0.04,0.11,0.16)*(1.-light);
        let haze=smoothstep(6.,27.,-p.z);
        c=mix(c,water_light(p.y),0.88*haze);
        // Occlusion beneath piers, and a cooler grade at the edges of the cave.
        let foot=min(min(abs(abs(p.x+5.03)-3.3),abs(abs(p.x-27.)-3.3)),min(abs(abs(p.x+26.18)-3.3),abs(abs(p.x-13.)-3.3)));
        let contact=1.-smoothstep(0.6,2.8,length(vec2(foot,(p.z+5.)*0.57)));
        let shade=1.-0.59*contact*light*(1.-smoothstep(-5.5,-3.,p.y));
        let edge=smoothstep(0.21,0.76,abs((p.x-view.world_position.x)/(view.world_position.z-p.z)));
        let roughness=0.58+0.35*fine.a;
        let wet=pow(max(0.,dot(n,normalize(vec3(-0.28,0.72,0.67)))),12.);
        c+=vec3(0.49,0.68,0.75)*wet*(1.-roughness)*(1.-haze)*0.56;
        c*=tint.w*shade*(1.-0.38*edge);
        c*=1.-0.32*smoothstep(0.2,2.5,p.z);
        if p.y>6.0 && p.z<0. {
            let eye=view.world_position;
            let plane=eye+(p-eye)*eye.z/(eye.z-p.z);
            let shore=plane.y-12.-wave(plane.x,t);
            // Above the surface the wet stone reflects skylight. Fade out
            // the projected underwater caustics before the rock dries.
            let dry=tint.rgb*(sun+grain+0.11)+vec3(0.045,0.10,0.135)+moss*vec3(0.11,0.09,0.01);
            c=mix(c,dry,smoothstep(-0.2,0.22,shore));
            c=mix(c,vec3(0.075,0.43,0.52),0.48*smoothstep(-1.14,0.,shore)*(1.-smoothstep(0.,0.12,shore)));
            c+=vec3(0.31,0.49,0.54)*(1.-smoothstep(0.,0.055+0.072*broad.g,abs(shore)));
        }
    }
    c=clamp(c,vec3(0.),vec3(1.));
    return vec4(c*c,1.);
}

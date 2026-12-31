#import bevy_pbr::forward_io::VertexOutput
#import bevy_pbr::mesh_view_bindings::{view,globals}
@group(#{MATERIAL_BIND_GROUP}) @binding(0) var field: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(1) var tile: sampler;

@group(#{MATERIAL_BIND_GROUP}) @binding(3) var<uniform> lighting:vec4<f32>;
@fragment
fn fragment(in:VertexOutput)->@location(0) vec4<f32> {
    let p=in.world_position.xyz;
    let n=normalize(in.world_normal);
    let eye=normalize(view.world_position-p);
    let wet=1.-smoothstep(11.95,12.05,p.y);
    let sun=normalize(vec3(-0.28,0.92,0.27));
    let shine=pow(max(0.,dot(n,normalize(eye+sun))),22.);
    let rim=pow(1.-abs(dot(n,eye)),3.)*max(n.y,0.);
    let uv=vec2(p.x*0.23,(p.y-0.62*p.z)*0.34);
    let flecks=textureSample(field,tile,uv+globals.time*vec2(0.027,-0.051));
    let light=max(dot(n,sun),0.);
    let caustic=wet*light*(0.09*flecks.g+0.07*flecks.b);
    var rgb=in.color.rgb*(0.84+0.19*light+0.17*(1.-wet));
    rgb+=vec3(0.74,0.91,1.)*(shine*0.18+rim*0.11+caustic);
    rgb=mix(rgb,rgb*vec3(1.13,0.78,0.83)+vec3(0.45,0.15,0.035)*(rim+shine+0.08)*light,1.-wet);
    let scan=lighting.w*(1.-smoothstep(0.1,1.5,globals.time-lighting.z));
    rgb*=mix(vec3(1.),vec3(0.26,0.42,0.66)+scan*0.33,lighting.x);
    let prism=0.5+0.5*cos(vec3(0.,2.094,4.188)+p.x*1.3+p.y*2.8+globals.time*3.);
    rgb=mix(rgb,rgb*(0.55+1.33*prism)+rim*prism*0.6,lighting.y);
    return vec4(rgb,1.);
}

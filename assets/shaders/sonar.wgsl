#import bevy_pbr::forward_io::VertexOutput
@group(#{MATERIAL_BIND_GROUP}) @binding(0) var<uniform> envelope:vec4<f32>;
@fragment
fn fragment(in:VertexOutput) -> @location(0) vec4<f32> {
    let d=abs(in.uv.x);
    let glow=0.34*(1.-d)*(1.-d)+0.56/(1.+180.*d*d);
    return vec4(vec3(0.16,0.82,1.)*glow*in.uv.y*envelope.x,0.);
}

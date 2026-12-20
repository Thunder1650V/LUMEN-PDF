#version 140
// Two nested bevels adapted from rust-glass (licenses/RUST-GLASS-MIT.txt).
uniform sampler2D scene,previous;
uniform float blend;
uniform vec4 box; // viewport dimensions, corner radius, device scale
uniform vec4 region; // top left, width, height in texture coordinates
uniform vec4 optics; // bend, band, softness, chromatic separation
uniform vec4 face; // dark, tint, source, light strength
uniform vec4 touch; // px, py, pressure, pulse radius
uniform vec2 light;
in vec2 uv;
out vec4 color;
float bevel(float fraction){
    float u=max(0.,1.-fraction);
    return 1.-sqrt(max(0.,1.-u*u));
}
void main(){
    vec2 size=box.xy;
    vec2 p=(uv-.5)*size;
    float radius=min(box.z,min(size.x,size.y)*.5);
    vec2 q=abs(p)-size*.5+radius;
    vec2 corner=max(q,vec2(0));
    float d=radius-length(corner)-min(max(q.x,q.y),0.);
    float coverage=smoothstep(-0.45,0.75,d*box.w);
    if(coverage<=0.) discard;
    vec2 n=sign(p)*(length(corner)>.0001?normalize(corner):(q.x>q.y?vec2(1.,0.):vec2(0.,1.)));
    float band=min(optics.y,min(size.x,size.y)*.32);
    float depth=max(d,0.);
    float bend=bevel(depth/band)-.27*bevel(depth/3.6);
    float facing=dot(n,light);
    vec2 offset=uv*size-touch.xy;
    float phase=clamp(1.-dot(offset,offset)/(touch.w*touch.w),0.,1.);
    float wave=phase*phase*touch.z;
    // The same scene continues across the entire lens. A flat face needs
    // just the filtered centre sample, without a second layer of frost.
    float rim=1.-smoothstep(0.,band,depth);
    bool desktop=face.z<.5;
    bool pill=face.z>2.5;
    bool curved=depth<band || abs(wave)>.002;
    if(pill && !curved){
        color=vec4(0.);
        return;
    }
    vec2 delta=-n*optics.x*bend-offset*(.48*wave);
    vec2 stepUV=region.zw/size;
    vec2 center=region.xy+uv*region.zw+delta*stepUV;
    vec4 sampleColor=texture(scene,center);
    vec3 c=sampleColor.rgb;
    if(curved){
        vec2 disp=delta*stepUV*(optics.w*facing);
        c.r=texture(scene,center+disp).r;
        c.b=texture(scene,center-disp).b;
        // A little diffusion at the curved rim only. Never widen the
        // sampling kernel as the distance from the edge increases.
        if(rim>.01 && optics.z>.0){
            vec2 k=stepUV*optics.z*rim;
            vec3 spread=(texture(scene,center+k).rgb+texture(scene,center-k).rgb)*.5;
            c=mix(c,spread,.23*rim);
        }
    }
    if(blend<1.) c=mix(texture(previous,center).rgb,c,blend);
    vec3 tint=mix(vec3(.985,.992,1.),vec3(.064,.075,.104),face.x);
    if(!pill){
        // Compress only the range that competes with the foreground.
        // Keep a positive slope so details survive even on a bright page.
        float lum=dot(c,vec3(.2126,.7152,.0722));
        float conflict=mix(1.-lum,lum,face.x);
        float limit=.15+.28*conflict;
        float protection=max(0.,conflict-limit)/max(.01,conflict-.08);
        float density=max(face.y,protection);
        c=mix(c,tint,density);
    }
    float edge=1.-smoothstep(.05,1.38,depth);
    float inside=exp(-depth*depth*.052);
    float glint=(.03+.48*pow(abs(facing),4.))*edge;
    float shine=(glint+.105*inside*max(0.,-facing)+.13*abs(wave))*face.w;
    c=mix(c*(1.-.12*inside*max(0.,facing)),vec3(1.),shine);
    float alpha=coverage;
    if(desktop){
        // Fall back to the compositor only outside the captured strips.
        // The desktop sample is premultiplied along their boundary.
        vec2 border=min(center,1.-center)/stepUV;
        float valid=smoothstep(0.,7.,min(border.x,border.y))*smoothstep(.35,1.,sampleColor.a);
        c=mix(mix(tint,vec3(1.),shine),c,valid);
        alpha*=mix(.18+.48*face.y,.95,valid);
    }else if(pill){
        alpha*=max(rim,min(1.,abs(wave)*3.));
    }
    color=vec4(c*alpha,alpha);
}

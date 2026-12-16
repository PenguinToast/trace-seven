// The first vec4 holds the effect (launch, encounter, ice stop or card stop)
// and, for a launch, the server's right edge.
// The rest are (x, y, distance along the curve, unused), in canvas coordinates.
// One short quad per curve segment. Its fragment shader needs only the local
// coordinates and head/tail distances, even for a trail across a large board.
export const runShader = /* wgsl */ `
@group(0) @binding(0) var<uniform> screen:vec4f;
@group(0) @binding(1) var<storage,read> points:array<vec4f>;

struct Vertex {
  @builtin(position) pos:vec4f,
  @location(0) local:vec2f,
  @location(1) @interpolate(flat) shape:u32,
  @location(2) @interpolate(flat) params:vec3f,
}

const line = 0u;
const tip = 1u;
const ring = 2u;
const sweep = 3u;
const fragments = 4u;
const tether = 1.;
const iceStop = 2.;
const cardStop = 3.;
const mint = vec3f(115,245,215)/255.;
const bright = vec3f(237,255,252)/255.;

// The head, tail and opacity use the same stops as the SVG streak and tether.
fn travel(t:f32, encounter:bool) -> vec3f {
  if (encounter) {
    if (t<.15) { return vec3f(.25,0,1)*t/.15; }
    if (t<.57) { return vec3f(.25+.75*(t-.15)/.42,0,1); }
    let tail = (t-.57)/.43;
    return vec3f(1,tail,1-tail);
  }
  let a = vec3f(.56,.13,1);
  let b = vec3f(.88,.42,1);
  let c = vec3f(1,.64,1);
  if (t<.25) { return a*t/.25; }
  if (t<.45) { return mix(a,b,(t-.25)/.2); }
  if (t<.60) { return mix(b,c,(t-.45)/.15); }
  return mix(c,vec3f(1,1,0),min(1.,(t-.60)/.25));
}

// CSS ease-out, cubic-bezier(0, 0, .58, 1), for the rings and horizontal sweep.
fn easeOut(t:f32) -> f32 {
  var x = sqrt(max(.00001,t));
  for (var i=0; i<3; i++) {
    x -= (x*x*(1.74-.74*x)-t)/(x*(3.48-2.22*x));
  }
  return x*x*(3.-2.*x);
}

fn vertex(p:vec2f, local:vec2f, shape:u32, params:vec3f) -> Vertex {
  return Vertex(vec4f((2.*p/screen.xy-1.)*vec2f(1,-1),0,1),local,shape,params);
}

@vertex fn vs(@builtin(vertex_index) id:u32) -> Vertex {
  let corners = array<vec2f,6>(vec2f(-1,-1), vec2f(1,-1), vec2f(-1,1),
                               vec2f(-1,1), vec2f(1,-1), vec2f(1,1));
  let corner = corners[id%6u];
  let quad = id/6u;
  let last = arrayLength(&points)-1u;
  let end = points[last];
  let mode = points[0].x;
  let encounter = mode==tether;
  let stopped = mode>=iceStop;
  // The 222 ms strike and 300 ms ring share the 465 ms shatter clock.
  let t = select(screen.z,screen.z*465./222.,stopped);
  let path = travel(t,encounter)*vec3f(end.z,end.z,1);
  if (quad>0u && quad<last) {
    let i = quad+select(0u,1u,corner.x>0.);
    let p = points[i];
    let tangent = normalize(points[min(i+1u,last)].xy-points[max(i-1u,1u)].xy);
    let side = 6.*corner.y;
    let cap = select(0.,6.*corner.x,i==1u || i==last);
    let pos = p.xy+tangent*cap+vec2f(-tangent.y,tangent.x)*side;
    return vertex(pos,vec2f(p.z+cap,side),line,path);
  }
  if (quad==last) {
    // If the source is offscreen, show only the marker's ring and fragments.
    if (last==1u) { return vertex(vec2f(0),vec2f(0),tip,vec3f(0)); }
    // Locate the head by arc length only for the six tip vertices.
    var lo = 1u;
    var hi = last;
    while (hi-lo>1u) {
      let idx = (hi+lo)/2u;
      if (points[idx].z<path.x) { lo=idx; } else { hi=idx; }
    }
    let a = points[lo];
    let b = points[hi];
    let center = mix(a.xy,b.xy,(path.x-a.z)/max(.0001,b.z-a.z));
    let p = corner*select(6.,16.,encounter);
    let opacity = select(path.z,1.,!encounter && t<.25);
    return vertex(center+p,p,tip,vec3f(0,0,opacity));
  }

  if (stopped) {
    if (quad==0u) { return vertex(vec2f(0),vec2f(0),ring,vec3f(0)); }
    if (quad==last+2u) {
      let burst = easeOut(clamp((screen.z-.26)/.74,0.,1.));
      let flash = easeOut(clamp((screen.z-.26)/.27,0.,1.));
      let p = corner*(17.+27.*burst);
      return vertex(end.xy+p,p,fragments,vec3f(burst,flash,screen.z));
    }
  }
  let origin = quad==0u;
  let elapsed = select(select((425.*t-225.)/200.,425.*t/178.,origin),
                       (465.*screen.z-120.)/300.,stopped);
  if (encounter || elapsed<0. || elapsed>1.) {
    return vertex(vec2f(0),vec2f(0),ring,vec3f(0));
  }
  let eased = easeOut(elapsed);
  if (quad==last+2u) {
    let extent = eased*(points[0].y-end.x);
    let p = vec2f(select(-2.,extent+2.,corner.x>0.),2.*corner.y);
    return vertex(end.xy+p,p,sweep,vec3f(extent,0,1.-eased));
  }
  let radius = 10.+20.*eased;
  let p = corner*(radius+2.);
  let center = select(end.xy,points[1].xy,origin);
  return vertex(center+p,p,ring,vec3f(radius,0,1.-eased));
}

fn cover(d:f32) -> f32 { return clamp(.5-d*screen.w,0.,1.); }
fn stroke(p:vec2f, lo:f32, hi:f32, radius:f32) -> f32 {
  return cover(length(vec2f(p.x-clamp(p.x,lo,hi),p.y))-radius);
}
fn ink(color:vec3f, alpha:f32) -> vec4f { return vec4f(color*alpha,alpha); }
fn over(top:vec4f, base:vec4f) -> vec4f { return top+base*(1.-top.a); }

@fragment fn fs(v:Vertex) -> @location(0) vec4f {
  let p = v.local;
  let h = v.params.x;
  let tail = v.params.y;
  let alpha = v.params.z;
  let mode = points[0].x;
  let encounter = mode==tether;
  var color = mint;
  if (mode==iceStop) { color=vec3f(255,137,111)/255.; }
  if (mode==cardStop) { color=vec3f(168,218,255)/255.; }
  if (v.shape==fragments) {
    // Fold the four mirrored V-shaped chips into one rounded line segment.
    let burst = v.params.x;
    let flash = v.params.y;
    let t = v.params.z;
    let size = 1.-.45*t;
    let r = 7.5+27.*burst+2.5*size;
    let q = abs(p);
    let local = vec2f(max(q.x,q.y)-r,min(q.x,q.y));
    let nearest = clamp((local.y-local.x)*.5,0.,5.*size);
    let d = length(local-vec2f(-nearest,nearest));
    let glow = .33*exp(-d*d/15.);
    let lit = mix(mix(mint,bright,min(1.,t/.26)),color,flash);
    let fade = select(1.-.12*flash, .88*(1.-t)/.47, t>.53);
    return fade*over(ink(lit,cover(d-1.25*size)),ink(color,glow));
  }
  if (v.shape==line) {
    if (encounter) {
      let glow = .24*alpha*stroke(p,tail,h,3.5);
      let core = alpha*stroke(p,tail,h,1.);
      return ink(vec3f(168,255,233)/255.,core+glow*(1.-core));
    }
    let glow = .19*alpha*stroke(p,tail,h,4.5);
    let body = .88*alpha*stroke(p,mix(h,tail,.9),h,1.8);
    let core = alpha*stroke(p,mix(h,tail,.42),h,.75);
    return over(ink(bright,core),ink(color,body+glow*(1.-body)));
  }
  if (v.shape==sweep) { return ink(bright,alpha*stroke(p,0.,h,.85)); }
  if (v.shape==tip && encounter) {
    // Approximate the blurred shadow of a 3px dot at a 4px standard deviation.
    let glow = .245*exp(-dot(p,p)/36.5);
    return alpha*over(ink(bright,cover(length(p)-3.)),ink(mint,glow));
  }
  let radius = select(h,4.,v.shape==tip);
  let q = abs(p);
  let x = clamp((q.x-q.y+radius)*.5,0.,radius);
  let edge = length(q-vec2f(x,radius-x));
  if (v.shape==tip) {
    return ink(bright,alpha*select(cover(edge-.5),1.,q.x+q.y<=4.));
  }
  return ink(color,alpha*cover(edge-.8));
}
`

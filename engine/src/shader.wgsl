// All colours are gamma-encoded sRGB; layers are premultiplied.

struct Vs { @builtin(position) pos: vec4f, @location(0) uv: vec2f }

@vertex fn vs(@builtin(vertex_index) i: u32) -> Vs {
  let p = vec2f(f32((i << 1u) & 2u), f32(i & 2u));
  return Vs(vec4f(p.x * 2.0 - 1.0, 1.0 - p.y * 2.0, 0.0, 1.0), p);
}

struct Layer {
  canvas: vec4f,  // w, h, seconds, shape of the picture
  rect: vec4f,    // centre x, y, half w, half h (pixels)
  rot: vec4f,     // cos, sin, quarter turns, opacity
  flip: vec4f,    // h, v, effect, effect amount
  crop: vec4f,
  adj0: vec4f,    // brightness, contrast, saturation, temperature
  adj1: vec4f,    // tint, highlights, shadows, vignette
  adj2: vec4f,    // grain, filter, filter amount, chroma range (<0 = off)
  mask: vec4f,    // kind, size, feather, invert
  key: vec4f,     // colour, 1 = only people
  look: vec4f,    // steadied view: a, b, x, y in picture heights
}
@group(0) @binding(0) var<uniform> u: Layer;
@group(0) @binding(1) var smp: sampler;
@group(0) @binding(2) var src: texture_2d<f32>;
@group(0) @binding(5) var people: texture_2d<f32>;

const LUMA = vec3f(0.2126, 0.7152, 0.0722);

// The mask is much coarser than the picture; averaging neighbours hides its steps.
fn person(uv: vec2f) -> f32 {
  let d = 0.75 / vec2f(textureDimensions(people));
  var sum = 0.0;
  for (var y = -1; y <= 1; y++) {
    for (var x = -1; x <= 1; x++) {
      sum += textureSampleLevel(people, smp, uv + d * vec2f(f32(x), f32(y)), 0.0).r;
    }
  }
  return sum / 9.0;
}

fn fetch(uv_in: vec2f) -> vec4f {
  var uv = clamp(uv_in, u.crop.xy, 1.0 - u.crop.zw);
  uv = select(uv, 1.0 - uv, u.flip.xy > vec2f(0.5));
  let q = (uv - 0.5) * vec2f(u.canvas.w, 1.0);
  uv = vec2f(u.look.x * q.x - u.look.y * q.y + u.look.z, u.look.y * q.x + u.look.x * q.y + u.look.w)
    / vec2f(u.canvas.w, 1.0) + 0.5;
  let there = select(1.0, smoothstep(0.4, 0.75, person(uv)), u.key.w > 0.5);
  let turns = i32(u.rot.z);
  if (turns == 1) { uv = vec2f(uv.y, 1.0 - uv.x); }
  if (turns == 2) { uv = 1.0 - uv; }
  if (turns == 3) { uv = vec2f(1.0 - uv.y, uv.x); }
  return textureSampleLevel(src, smp, uv, 0.0) * there;
}

fn hash(p: vec2f) -> f32 {
  var q = fract(vec3f(p.xyx) * 0.1031);
  q += dot(q, q.yzx + 33.33);
  return fract((q.x + q.y) * q.z);
}

fn effect_sample(uv0: vec2f) -> vec4f {
  let fx = i32(u.flip.z);
  let a = u.flip.w;
  let t = u.canvas.z;
  let aspect = u.rect.z / max(u.rect.w, 1.0);
  var uv = uv0;
  switch fx {
    case 1 { // pixelate
      let n = vec2f(mix(160.0, 10.0, sqrt(a)) * vec2f(aspect, 1.0));
      return fetch((floor(uv * n) + 0.5) / n);
    }
    case 2 { // rgb split
      let d = vec2f(0.03 * a * (0.7 + 0.3 * sin(t * 9.0)), 0.0);
      let l = fetch(uv - d); let m = fetch(uv); let r = fetch(uv + d);
      return vec4f(l.r, m.g, r.b, max(m.a, max(l.a, r.a)));
    }
    case 3 { uv.x += sin(uv.y * 24.0 + t * 5.0) * 0.04 * a; return fetch(uv); }
    case 4 { return mix(fetch(uv), fetch(vec2f(0.5 - abs(uv.x - 0.5), uv.y)), step(0.001, a)); }
    case 8 { // edges
      let e = vec2f(1.0) / max(u.rect.zw * 2.0, vec2f(1.0));
      let gx = dot(fetch(uv + vec2f(e.x, 0.0)).rgb - fetch(uv - vec2f(e.x, 0.0)).rgb, LUMA);
      let gy = dot(fetch(uv + vec2f(0.0, e.y)).rgb - fetch(uv - vec2f(0.0, e.y)).rgb, LUMA);
      let c = fetch(uv);
      return vec4f(mix(c.rgb, vec3f(clamp(length(vec2f(gx, gy)) * 4.0, 0.0, 1.0)) * c.a, a), c.a);
    }
    default { return fetch(uv); }
  }
}

fn saturate_by(c: vec3f, s: f32) -> vec3f { return mix(vec3f(dot(c, LUMA)), c, s); }

fn filtered(c: vec3f, id: i32) -> vec3f {
  let l = dot(c, LUMA);
  switch id {
    case 1 { return pow(c, vec3f(0.86, 1.0, 1.2)) * vec3f(1.05, 0.98, 0.88) + vec3f(0.03, 0.01, 0.0); }
    case 2 { return saturate_by(pow(c, vec3f(1.15, 1.0, 0.85)), 0.85) + vec3f(0.0, 0.015, 0.04); }
    case 3 { let k = smoothstep(0.05, 0.95, l); return vec3f(k); }
    case 4 { return saturate_by(c * vec3f(0.96, 1.06, 0.92), 1.2) + vec3f(0.01, 0.02, 0.0); }
    case 5 { return mix(vec3f(0.16, 0.08, 0.30), vec3f(1.0, 0.86, 0.70), c * 0.75 + l * 0.25); }
    case 6 { return saturate_by(c, 0.7) * 0.82 + 0.10; }
    case 7 { return saturate_by(mix(c, smoothstep(vec3f(0.0), vec3f(1.0), c), 0.7), 1.35); }
    case 8 { return vec3f(l) * vec3f(1.08, 0.90, 0.68) + vec3f(0.06, 0.03, 0.0); }
    default { return c; }
  }
}

fn heart(p0: vec2f) -> f32 {
  let p = vec2f(abs(p0.x), 0.55 - p0.y) ;
  if (p.x + p.y > 1.0) { return length(p - vec2f(0.25, 0.75)) - 0.3536; }
  let q = p - 0.5 * max(p.x + p.y, 0.0);
  return min(length(p - vec2f(0.0, 1.0)), length(q)) * sign(p.x - p.y);
}
fn star(p0: vec2f) -> f32 {
  let an = 0.6283185;
  let r = length(p0);
  let ang = atan2(p0.x, -p0.y);
  let m = abs(fract(ang / (2.0 * an) + 0.5) - 0.5) * 2.0 * an;
  let q = r * vec2f(cos(m), sin(m));
  // Edge from the outer tip (1, 0) to the inner corner.
  let inner = 0.42 * vec2f(cos(an), sin(an));
  let e = inner - vec2f(1.0, 0.0);
  let n = normalize(vec2f(-e.y, e.x)) ;
  return -dot(q - vec2f(1.0, 0.0), n);
}

fn mask_alpha(uv: vec2f) -> f32 {
  let kind = i32(u.mask.x);
  if (kind == 0) { return 1.0; }
  let k = min(u.rect.z, u.rect.w);
  let p = (uv * 2.0 - 1.0) * u.rect.zw / max(k, 1.0);
  let s = max(u.mask.y, 0.001);
  var d = 0.0;
  switch kind {
    case 1 { d = length(p) - s; }
    case 2 { let q = abs(p) - vec2f(s * u.rect.z / k, s * u.rect.w / k); d = max(q.x, q.y); }
    case 3 { d = abs(p.y) - s; }
    case 4 { d = heart(p / (s * 1.6)) * s * 1.6; }
    default { d = star(p / s) * s; }
  }
  let f = max(u.mask.z, 1.5 / max(k, 1.0));
  let m = 1.0 - smoothstep(-f, f, d);
  return select(m, 1.0 - m, u.mask.w > 0.5);
}

@fragment fn fs_layer(in: Vs) -> @location(0) vec4f {
  let d = in.uv * u.canvas.xy - u.rect.xy;
  let local = vec2f(d.x * u.rot.x + d.y * u.rot.y, d.y * u.rot.x - d.x * u.rot.y);
  let uv = local / (u.rect.zw * 2.0) + 0.5;
  // Anti-aliased edge of the cropped rectangle, in pixels.
  let lo = (uv - u.crop.xy) * u.rect.zw * 2.0;
  let hi = (1.0 - u.crop.zw - uv) * u.rect.zw * 2.0;
  let edge = clamp(min(min(lo.x, lo.y), min(hi.x, hi.y)) + 0.5, 0.0, 1.0);
  if (edge <= 0.0) { return vec4f(0.0); }

  let s = effect_sample(uv);
  var a = s.a;
  var c = s.rgb / max(a, 0.0001);

  if (u.adj2.w >= 0.0) {
    let cc = c - dot(c, LUMA);
    let kc = u.key.rgb - dot(u.key.rgb, LUMA);
    let r = u.adj2.w * 0.9;
    a *= smoothstep(r * 0.6, r * 0.6 + 0.12, distance(cc, kc));
    if (u.key.g > max(u.key.r, u.key.b)) { c.g = min(c.g, max(c.r, c.b)); }
    if (u.key.b > max(u.key.r, u.key.g)) { c.b = min(c.b, max(c.r, c.g)); }
  }

  let fx = i32(u.flip.z);
  let amt = u.flip.w;
  let t = u.canvas.z;
  if (fx == 5) { c *= 1.0 - amt * 0.6 * step(0.5, fract(uv.y * 110.0 + t * 1.5)); }
  if (fx == 6) { let n = floor(mix(24.0, 3.0, sqrt(amt))); c = floor(c * n + 0.5) / n; }
  if (fx == 7) { c = mix(c, 1.0 - c, min(amt * 2.0, 1.0)); }
  if (fx == 11) { c = mix(c, vec3f(1.0), amt * step(0.82, fract(t * 2.0))); } // under 3 flashes a second

  c = mix(c, clamp(filtered(c, i32(u.adj2.y)), vec3f(0.0), vec3f(1.0)), u.adj2.z);
  c += u.adj0.x * 0.5;
  c = (c - 0.5) * (1.0 + u.adj0.y * select(0.8, 1.2, u.adj0.y > 0.0)) + 0.5;
  let l = clamp(dot(c, LUMA), 0.0, 1.0);
  c += u.adj1.y * 0.35 * l * l + u.adj1.z * 0.35 * (1.0 - l) * (1.0 - l);
  c = saturate_by(c, 1.0 + u.adj0.z * select(1.0, 1.5, u.adj0.z > 0.0));
  c += vec3f(0.12, 0.0, -0.12) * u.adj0.w + vec3f(0.06, -0.10, 0.06) * u.adj1.x;
  c *= 1.0 - u.adj1.w * smoothstep(0.35, 1.0, length((uv - 0.5) * 1.3));
  c += (hash(floor(in.uv * u.canvas.xy) + fract(t * 7.13) * 911.0) - 0.5) * u.adj2.x * 0.4;

  a *= edge * mask_alpha(uv) * u.rot.w;
  return vec4f(clamp(c, vec3f(0.0), vec3f(1.0)) * a, a);
}

struct Blur { step: vec4f }  // texel step x, y
@group(0) @binding(0) var<uniform> b: Blur;

@fragment fn fs_blur(in: Vs) -> @location(0) vec4f {
  var sum = vec4f(0.0);
  var w = 0.0;
  for (var i = -16; i <= 16; i++) {
    let x = f32(i) / 16.0;
    let g = exp(-4.5 * x * x);
    sum += textureSampleLevel(src, smp, in.uv + b.step.xy * f32(i), 0.0) * g;
    w += g;
  }
  return sum / w;
}

struct Comp { a: vec4f }  // transition (-1 = none), progress, blend, aspect
@group(0) @binding(0) var<uniform> m: Comp;
@group(0) @binding(3) var base: texture_2d<f32>;
@group(0) @binding(4) var other: texture_2d<f32>;

// `src` is the incoming clip and `other` the outgoing one.
fn pick(which: bool, uv: vec2f) -> vec4f {
  let ok = all(uv >= vec2f(0.0)) && all(uv <= vec2f(1.0));
  let c = select(textureSampleLevel(other, smp, uv, 0.0), textureSampleLevel(src, smp, uv, 0.0), which);
  return select(vec4f(0.0), c, ok);
}
fn over(top: vec4f, under: vec4f) -> vec4f { return top + under * (1.0 - top.a); }

fn transition(uv: vec2f) -> vec4f {
  let p = m.a.y;
  let e = p * p * (3.0 - 2.0 * p);
  switch i32(m.a.x) {
    case 0 { return mix(pick(false, uv), pick(true, uv), p); }
    case 1, 2 {
      let c = pick(p >= 0.5, uv);
      let k = 1.0 - abs(p * 2.0 - 1.0);
      let to = select(vec3f(0.0), vec3f(1.0), i32(m.a.x) == 2);
      return vec4f(mix(c.rgb, to * c.a, k), c.a);
    }
    case 3 { return over(pick(true, uv - vec2f(1.0 - e, 0.0)), pick(false, uv)); }
    case 4 { return over(pick(true, uv - vec2f(0.0, 1.0 - e)), pick(false, uv)); }
    case 5 { return over(pick(true, uv - vec2f(1.0 - e, 0.0)), pick(false, uv + vec2f(e, 0.0))); }
    case 6 { return mix(pick(false, uv), pick(true, uv), 1.0 - smoothstep(e * 1.04 - 0.04, e * 1.04, uv.x)); }
    case 7 {
      let q = (uv - 0.5) * vec2f(m.a.w, 1.0);
      let r = length(q) / length(vec2f(m.a.w, 1.0) * 0.5);
      return mix(pick(false, uv), pick(true, uv), 1.0 - smoothstep(e * 1.04 - 0.04, e * 1.04, r));
    }
    case 8 {
      let o = pick(false, (uv - 0.5) / (1.0 + e) + 0.5);
      let i = pick(true, (uv - 0.5) / (0.6 + 0.4 * e) + 0.5);
      return over(i * e, o * (1.0 - e * (1.0 - step(0.999, i.a))));
    }
    default {
      let first = p < 0.5;
      let k = select(1.0 - p, p, first) * 2.0;
      let an = select(-1.0, 1.0, first) * k * k * 3.14159;
      let q = (uv - 0.5) * vec2f(m.a.w, 1.0) * (1.0 + k);
      let r = vec2f(q.x * cos(an) - q.y * sin(an), q.x * sin(an) + q.y * cos(an)) / vec2f(m.a.w, 1.0) + 0.5;
      return pick(!first, r);
    }
  }
}

fn blend(b0: vec3f, s: vec3f) -> vec3f {
  switch i32(m.a.z) {
    case 1 { return b0 * s; }
    case 2 { return 1.0 - (1.0 - b0) * (1.0 - s); }
    case 3 { return select(1.0 - 2.0 * (1.0 - b0) * (1.0 - s), 2.0 * b0 * s, b0 < vec3f(0.5)); }
    case 4 { return min(b0 + s, vec3f(1.0)); }
    case 5 { return min(b0, s); }
    case 6 { return max(b0, s); }
    case 7 { return abs(b0 - s); }
    default { return s; }
  }
}

@fragment fn fs_comp(in: Vs) -> @location(0) vec4f {
  let under = textureSampleLevel(base, smp, in.uv, 0.0).rgb;
  var top = vec4f(0.0);
  if (m.a.x < -0.5) { top = textureSampleLevel(src, smp, in.uv, 0.0); } else { top = transition(in.uv); }
  if (i32(m.a.z) == 0) { return vec4f(top.rgb + under * (1.0 - top.a), 1.0); }
  let s = top.rgb / max(top.a, 0.0001);
  return vec4f(mix(under, blend(under, s), top.a), 1.0);
}

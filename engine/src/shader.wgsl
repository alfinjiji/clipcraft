// All colours are gamma-encoded sRGB; layers are premultiplied.
// In HDR, 1 is ordinary white and light goes up to about 2.06.
const DEEP: bool = false; // render.rs turns this on
// Turned on for pictures that nothing special is done to: phones take several times as long for a
// shader that could do everything, even if it does not. `Painter` knows what is left out.
const PLAIN: bool = false;

// How far a colour is beyond white. Colours are changed without that and get it back after.
fn beyond(c: vec3f) -> f32 {
  if (!DEEP) { return 1.0; }
  return max(1.0, max(c.r, max(c.g, c.b)));
}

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
  more: vec4f,    // sharpen, smooth skin, 1 = colours are mixed, 1 = curves
  place: vec4f,   // mask centre x, y, cos, sin
  mixer: array<vec4f, 6>, // hue, saturation, lightness of red, yellow, green, cyan, blue, magenta; w: strength of the look, number of warps, way to the next frame, number of corners, 1 = make-up, whiter teeth
  curves: array<vec4f, 5>, // what 0, 1/4, 1/2, 3/4, 1 become, for red, green, blue and all light
  warps: array<vec4f, 80>, // in pairs: centre, reach, growth; shift. In picture heights
  corners: array<vec4f, 16>, // of a drawn mask, two in each
  makeup: array<vec4f, 3>, // colour and strength on lips, cheeks and eyelids
  bands: array<vec4f, 20>, // of a body, in pairs: middle, direction; half length, reach aside, how much narrower
  plane: array<vec4f, 3>, // from pixels to the picture when it leans: three columns; w: 1 = it does, blur behind people
  behind: array<vec4f, 3>, // from the picture to the background and to what was painted: two moves; one over their sizes, 0 = none
  rows: array<vec4f, 2>, // top of the head, hip and ankle: where they were and where they go; w of the second: how round the corners are
  wheels: array<vec4f, 3>, // what shadows, middle and highlights get; w: 1 = they do
  keying: vec4f, // soft edge, how much spill is taken off
}
@group(0) @binding(0) var<uniform> u: Layer;
@group(0) @binding(1) var smp: sampler;
@group(0) @binding(2) var src: texture_2d<f32>;
@group(0) @binding(5) var people: texture_2d<f32>;
@group(0) @binding(6) var table: texture_2d<f32>;
@group(0) @binding(7) var later: texture_2d<f32>;
@group(0) @binding(8) var flow: texture_2d<f32>; // right, left, down, up
@group(0) @binding(9) var places: texture_2d<f32>; // of make-up: lips, cheeks, eyelids, teeth

@group(0) @binding(10) var plate: texture_2d<f32>; // what is behind something taken out
@group(0) @binding(11) var painted: texture_2d<f32>; // where that was
@group(0) @binding(12) var tints: texture_2d<f32>; // how the background's colour differs there
@group(0) @binding(13) var soft: texture_2d<f32>; // all but the people, blurred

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

// Where to look so that parts of a face or body seem moved. `face.rs` and `body.rs` check that this never folds.
fn reshaped(p: vec2f) -> vec2f {
  var q = p;
  // Rows for longer legs. Beyond the picture's edge nothing moves.
  let to = vec4f(u.rows[1].xyz, 0.5);
  let was = vec4f(u.rows[0].xyz, 0.5);
  if (u.rows[0].w > 0.5 && abs(q.y) < 0.5) {
    let start = vec4f(-0.5, to.xyz);
    let old = vec4f(-0.5, was.xyz);
    let part = clamp((vec4f(q.y) - start) / max(to - start, vec4f(1e-4)), vec4f(0.0), vec4f(1.0));
    q.y = -0.5 + dot(part, was - old);
  }
  var out = q;
  for (var i = 0; i < 10; i++) {
    let b = u.bands[i * 2 + 1];
    if (b.z != 0.0) {
      let at = u.bands[i * 2];
      let d = q - at.xy;
      let aside = d.y * at.z - d.x * at.w;
      let e = vec2f(dot(d, at.zw), aside) / b.xy;
      let k = max(vec2f(1.0) - e * e, vec2f(0.0));
      out += vec2f(-at.w, at.z) * k.x * k.x * k.y * k.y * b.z * aside;
    }
  }
  let n = i32(u.mixer[1].w);
  for (var i = 0; i < n; i++) {
    let w = u.warps[i * 2];
    let d = (q - w.xy) / w.z;
    let k = max(1.0 - dot(d, d), 0.0);
    out -= (u.warps[i * 2 + 1].xy + w.w * (q - w.xy)) * k * k;
  }
  return out;
}

// The picture, or a moment on the way to the next frame: both are moved to meet there.
fn moment(uv: vec2f) -> vec4f {
  let f = u.mixer[2].w;
  if (f <= 0.0) { return textureSampleLevel(src, smp, uv, 0.0); }
  let m = textureSampleLevel(flow, smp, uv, 0.0);
  let d = m.xz - m.yw;
  return mix(textureSampleLevel(src, smp, uv - d * f, 0.0), textureSampleLevel(later, smp, uv + d * (1.0 - f), 0.0), f);
}

// The picture without what was painted over. `q` is in picture heights from the centre.
fn without(s: vec4f, q: vec2f) -> vec4f {
  let a = u.behind[0];
  let b = u.behind[1];
  let k = u.behind[2];
  let m = vec2f(b.x * q.x - b.y * q.y + b.z, b.y * q.x + b.x * q.y + b.w) * k.zw;
  if (any(abs(m - 0.5) > vec2f(0.5))) { return s; }
  let p = vec2f(a.x * q.x - a.y * q.y + a.z, a.y * q.x + a.x * q.y + a.w) * k.xy;
  let c = textureSampleLevel(plate, smp, p, 0.0).rgb + (textureSampleLevel(tints, smp, m, 0.0).rgb - 128.0 / 255.0) * 2.0;
  return vec4f(mix(s.rgb, max(c, vec3f(0.0)) * s.a, textureSampleLevel(painted, smp, m, 0.0).r), s.a);
}

// Make-up colours the skin but keeps its light and shade.
fn made_up(s: vec4f, uv: vec2f) -> vec4f {
  let m = textureSampleLevel(places, smp, uv, 0.0) * vec4f(u.makeup[0].w, u.makeup[1].w, u.makeup[2].w, u.mixer[5].w);
  let light = beyond(s.rgb);
  var c = s.rgb / light;
  let l = dot(c, LUMA);
  c = mix(c, u.makeup[0].rgb * (0.3 + 1.2 * l) + 0.25 * smoothstep(0.6, 1.0, l), m.x * 0.85);
  c = mix(c, c * (0.35 + 0.75 * u.makeup[1].rgb), m.y * 0.8);
  c = mix(c, c * (0.15 + u.makeup[2].rgb), m.z * 0.8);
  c = mix(c, min(vec3f(l) * vec3f(1.12, 1.12, 1.1) + 0.06, vec3f(1.0)), m.w * smoothstep(0.3, 0.5, l) * 0.8);
  return vec4f(c * light, s.a);
}

fn fetch(uv_in: vec2f) -> vec4f {
  var uv = clamp(uv_in, u.crop.xy, 1.0 - u.crop.zw);
  uv = select(uv, 1.0 - uv, u.flip.xy > vec2f(0.5));
  let q = (uv - 0.5) * vec2f(u.canvas.w, 1.0);
  let seen = vec2f(u.look.x * q.x - u.look.y * q.y + u.look.z, u.look.y * q.x + u.look.x * q.y + u.look.w);
  var meant = seen;
  if (!PLAIN) { meant = reshaped(seen); }
  uv = meant / vec2f(u.canvas.w, 1.0) + 0.5;
  var there = 1.0;
  if (!PLAIN && u.key.w > 0.5) { there = smoothstep(0.4, 0.75, person(uv)); }
  let upright = uv;
  let turns = i32(u.rot.z);
  if (turns == 1) { uv = vec2f(uv.y, 1.0 - uv.x); }
  if (turns == 2) { uv = 1.0 - uv; }
  if (turns == 3) { uv = vec2f(1.0 - uv.y, uv.x); }
  if (PLAIN) { return textureSampleLevel(src, smp, uv, 0.0); }
  var s = moment(uv);
  if (u.behind[2].x > 0.0) { s = without(s, (upright - 0.5) * vec2f(u.canvas.w, 1.0)); }
  if (u.mixer[4].w > 0.5) { s = made_up(s, upright); }
  if (u.key.w > 1.5) {
    let b = textureSampleLevel(soft, smp, upright, 0.0);
    return mix(vec4f(b.rgb / max(b.a, 0.004) * s.a, s.a), s, there);
  }
  return s * there;
}

fn hash(p: vec2f) -> f32 {
  var q = fract(vec3f(p.xyx) * 0.1031);
  q += dot(q, q.yzx + 33.33);
  return fract((q.x + q.y) * q.z);
}

// How often an effect looks at the picture.
fn looks(fx: i32) -> i32 {
  switch fx {
    case 4, 15, 27 { return 2; }
    case 2, 16 { return 3; }
    case 8, 23, 28, 37 { return 5; }
    case 12, 29 { return 25; }
    case 13 { return 16; }
    default { return 1; }
  }
}

// Video tape: lines tremble, a band of noise wanders. The new x, and how much noise there is.
fn tape(uv: vec2f, a: f32, t: f32) -> vec2f {
  let band = 1.0 - smoothstep(0.0, 0.05, abs(uv.y - fract(1.0 - t * 0.13)));
  return vec2f(uv.x + (hash(vec2f(floor(uv.y * 240.0), floor(t * 24.0))) - 0.5) * (0.004 + 0.05 * band) * a, band);
}

// Where an effect looks for the `i`th time.
fn look_at(fx: i32, i: i32, uv: vec2f, aspect: f32, a: f32, t: f32) -> vec2f {
  let side = f32(i) - 1.0;
  switch fx {
    case 1 { // pixelate
      let n = vec2f(mix(160.0, 10.0, sqrt(a)) * vec2f(aspect, 1.0));
      return (floor(uv * n) + 0.5) / n;
    }
    case 2 { return uv + vec2f(0.03 * a * (0.7 + 0.3 * sin(t * 9.0)), 0.0) * side; } // rgb split
    case 3 { return vec2f(uv.x + sin(uv.y * 24.0 + t * 5.0) * 0.04 * a, uv.y); }
    case 4 { return select(uv, vec2f(0.5 - abs(uv.x - 0.5), uv.y), i == 1); }
    case 8, 28, 37 { // edges, and lines of light: right, left, down, up
      let e = vec2f(1.0) / max(u.rect.zw * 2.0, vec2f(1.0));
      let way = select(1.0, -1.0, i % 2 == 0);
      return uv + e * way * vec2f(f32(i == 1 || i == 2), f32(i > 2));
    }
    case 12, 29 { // glow, soft focus: a spiral around the point
      if (i == 0) { return uv; }
      let an = side * 2.39996;
      return uv + vec2f(cos(an) / aspect, sin(an)) * select(0.035, 0.05, fx == 12) * sqrt((side + 0.5) / 24.0);
    }
    case 13 { return (uv - 0.5) * (1.0 - a * 0.35 * f32(i) / 16.0) + 0.5; } // zoom blur
    case 14 { // fisheye
      let q = (uv - 0.5) * 2.0;
      let r = length(q) / 1.41421;
      return q * mix(1.0, 0.45 + 0.55 * r * r, a) * 0.5 + 0.5;
    }
    case 15 { // kaleidoscope
      if (i == 0) { return uv; }
      let q = (uv - 0.5) * vec2f(aspect, 1.0);
      let part = 6.28318 / (4.0 + 2.0 * floor(a * 4.0));
      let an = abs(fract(atan2(q.y, q.x) / part + 0.25) - 0.5) * part;
      return vec2f(cos(an), sin(an)) * length(q) / vec2f(aspect, 1.0) + 0.5;
    }
    case 16 { // glitch: strips jump sideways a few times a second
      let beat = floor(t * 7.0);
      let strip = floor(uv.y * 18.0);
      let on = step(1.0 - 0.45 * a, hash(vec2f(strip, beat)));
      return uv + vec2f((hash(vec2f(strip + 7.0, beat)) - 0.5) * 0.25 * a * on + 0.012 * a * (0.4 + on) * side, 0.0);
    }
    case 17 { // old film: the frame trembles
      let n = floor(t * 12.0);
      return uv + (vec2f(hash(vec2f(n, 1.0)), hash(vec2f(n, 2.0))) - 0.5) * vec2f(0.004, 0.014) * a;
    }
    case 20 { // magnify, about the middle of the mask
      let c = u.place.xy / 2.0 + 0.5;
      return c + (uv - c) / (1.0 + 3.0 * a);
    }
    case 21 { // hexagons
      let size = mix(0.008, 0.07, sqrt(a));
      let q = uv * vec2f(aspect, 1.0) / size;
      let s = vec2f(1.0, 1.7320508);
      let one = (floor(q / s) + 0.5) * s;
      let two = (floor(q / s - 0.5) + 1.0) * s;
      let near = select(two, one, distance(q, one) < distance(q, two));
      return near * size / vec2f(aspect, 1.0);
    }
    case 23 { // video tape: around the point from left to right
      let x = select(f32(i) - select(3.0, 2.0, i > 2), 0.0, i == 0);
      return vec2f(tape(uv, a, t).x + 0.007 * a * x, uv.y);
    }
    case 25 { // swirl
      let q = (uv - 0.5) * vec2f(aspect, 1.0);
      let k = max(1.0 - length(q) * 2.0, 0.0);
      let an = k * k * a * 7.0;
      return vec2f(q.x * cos(an) - q.y * sin(an), q.x * sin(an) + q.y * cos(an)) / vec2f(aspect, 1.0) + 0.5;
    }
    case 26 { // ripples
      let q = (uv - 0.5) * vec2f(aspect, 1.0);
      let r = length(q);
      return uv + q / max(r, 0.001) * sin(r * 45.0 - t * 7.0) * 0.02 * a / vec2f(aspect, 1.0);
    }
    case 27 { return select(uv, fract(uv * 2.0), i == 1); }
    case 36 { // hot air rises
      let k = uv.y * 26.0 + t * 5.0;
      return uv + vec2f(sin(k) + 0.6 * sin(k * 2.3 + uv.x * 9.0), 0.5 * cos(k * 1.4 + uv.x * 14.0)) * 0.007 * a * side;
    }
    default { return uv; }
  }
}

// `fetch` is large, and the compiler of Windows copies it to every place that calls it, which
// once took it four times as long, for every preview and every export. So all effects share one call: where to look, then what to make of it.
fn effect_sample(uv: vec2f) -> vec4f {
  if (PLAIN) { return fetch(uv); }
  let fx = i32(u.flip.z);
  let a = u.flip.w;
  let t = u.canvas.z;
  let aspect = u.rect.z / max(u.rect.w, 1.0);
  var k: array<vec4f, 5>;
  var sum = vec4f(0.0); // of all but the first, which is the point itself
  let n = looks(fx);
  for (var i = 0; i < n; i++) {
    var s = fetch(look_at(fx, i, uv, aspect, a, t));
    if (i < 5) { k[i] = s; }
    if (fx == 12) { s = vec4f(max(s.rgb - 0.45, vec3f(0.0)) * 1.8 / 24.0, 0.0); }
    if (i > 0) { sum += s; }
  }
  let c = k[0];
  switch fx {
    case 2, 16 { return vec4f(c.r, k[1].g, k[2].b, max(k[1].a, max(c.a, k[2].a))); }
    case 4, 15, 27 { return mix(c, k[1], step(0.001, a)); }
    case 8, 28, 37 {
      let g = length(vec2f(dot(k[1].rgb - k[2].rgb, LUMA), dot(k[3].rgb - k[4].rgb, LUMA)));
      if (fx == 37) { // flat colours with ink around them
        let n = 5.0;
        let flat = floor(saturate_by(c.rgb, 1.35) * n + 0.5) / n;
        return vec4f(mix(c.rgb, clamp(flat, vec3f(0.0), vec3f(c.a)) * (1.0 - smoothstep(0.1, 0.32, g)), a), c.a);
      }
      if (fx == 28) {
        let k = clamp(g * 5.0, 0.0, 1.0);
        let tone = 0.5 + 0.5 * cos(6.28318 * (vec3f(0.0, 0.33, 0.67) + uv.x * 0.6 + uv.y * 0.4 + t * 0.15));
        return vec4f(mix(c.rgb, c.rgb * 0.18 + mix(tone, vec3f(1.0), k * k * 0.5) * k * c.a, a), c.a);
      }
      return vec4f(mix(c.rgb, vec3f(clamp(g * 4.0, 0.0, 1.0)) * c.a, a), c.a);
    }
    case 12 { return vec4f(max(c.rgb, min(1.0 - (1.0 - c.rgb) * (1.0 - sum.rgb * a * 1.6 * c.a), vec3f(c.a))), c.a); }
    case 13 { return (c + sum) / 16.0; }
    case 23 { // colours run
      let now = tape(uv, a, t);
      let l = dot(c.rgb, LUMA);
      let soft = sum / 4.0;
      let run = soft.rgb - dot(soft.rgb, LUMA) + l;
      let lines = 1.0 - 0.18 * a * step(0.5, fract(uv.y * 240.0));
      let noise = now.y * a * 0.5 * step(0.7, hash(vec2f(floor(now.x * 200.0), floor(uv.y * 240.0) + floor(t * 24.0))));
      return vec4f(clamp(mix(c.rgb, run, a) * lines + noise * c.a, vec3f(0.0), vec3f(max(c.a, l))), c.a);
    }
    case 29 {
      let s = sum / 24.0;
      return vec4f(mix(c.rgb, c.rgb + s.rgb - c.rgb * s.rgb / max(c.a, 0.0001), a * 0.45) * 0.9 + s.rgb * 0.1, c.a);
    }
    default { return c; }
  }
}

fn to_hsl(c: vec3f) -> vec3f {
  let hi = max(c.r, max(c.g, c.b));
  let lo = min(c.r, min(c.g, c.b));
  let d = hi - lo;
  let l = (hi + lo) / 2.0;
  if (d < 0.0001) { return vec3f(0.0, 0.0, l); }
  var h = (c.r - c.g) / d + 4.0;
  if (hi == c.r) { h = (c.g - c.b) / d; } else if (hi == c.g) { h = (c.b - c.r) / d + 2.0; }
  return vec3f(fract(h / 6.0 + 1.0), d / max(1.0 - abs(2.0 * l - 1.0), 0.0001), l);
}
fn from_hsl(c: vec3f) -> vec3f {
  let k = clamp(abs(fract(vec3f(c.x) + vec3f(0.0, 2.0, 1.0) / 3.0) * 6.0 - 3.0) - 1.0, vec3f(0.0), vec3f(1.0));
  return c.z + c.y * (k - 0.5) * (1.0 - abs(2.0 * c.z - 1.0));
}

// Changes each colour by itself; between two colours the change is shared.
fn mixed(c0: vec3f) -> vec3f {
  var c = to_hsl(clamp(c0, vec3f(0.0), vec3f(1.0)));
  let at = c.x * 6.0;
  let i = i32(floor(at)) % 6;
  let f = smoothstep(0.0, 1.0, fract(at));
  let m = mix(u.mixer[i].xyz, u.mixer[(i + 1) % 6].xyz, f);
  // Greys have no colour to change.
  let sure = smoothstep(0.03, 0.2, c.y * (1.0 - abs(2.0 * c.z - 1.0)));
  c.x = fract(c.x + m.x * sure / 6.0 + 1.0);
  c.y = clamp(c.y * (1.0 + m.y * sure), 0.0, 1.0);
  c.z = clamp(c.z + m.z * sure * 0.3, 0.0, 1.0);
  return from_hsl(c);
}

// A look: 33 squares side by side, one for each blue.
fn looked(c: vec3f) -> vec3f {
  let q = clamp(c, vec3f(0.0), vec3f(1.0)) * 32.0;
  let square = min(floor(q.b), 31.0);
  let at = vec2f((q.r + 0.5) / 1089.0, (q.g + 0.5) / 33.0);
  let a = textureSampleLevel(table, smp, at + vec2f(square / 33.0, 0.0), 0.0).rgb;
  let b = textureSampleLevel(table, smp, at + vec2f((square + 1.0) / 33.0, 0.0), 0.0).rgb;
  return mix(a, b, q.b - square);
}

fn curve_slope(i: i32) -> vec4f {
  if (i == 0) { return u.curves[1] - u.curves[0]; }
  if (i == 4) { return u.curves[4] - u.curves[3]; }
  let a = u.curves[i] - u.curves[i - 1];
  let b = u.curves[i + 1] - u.curves[i];
  // Flat at a turn, so the line never overshoots its points.
  return select(vec4f(0.0), 2.0 * a * b / (a + b), a * b > vec4f(0.0));
}
fn curve_at(x: f32) -> vec4f {
  let p = clamp(x, 0.0, 1.0) * 4.0;
  let i = min(i32(p), 3);
  let f = p - f32(i);
  let g = f * f * (3.0 - 2.0 * f);
  return mix(u.curves[i], u.curves[i + 1], g) + curve_slope(i) * f * (1.0 - f) * (1.0 - f)
    - curve_slope(i + 1) * f * f * (1.0 - f);
}
fn curved(c: vec3f) -> vec3f {
  let d = vec3f(curve_at(c.r).w, curve_at(c.g).w, curve_at(c.b).w);
  return vec3f(curve_at(d.r).r, curve_at(d.g).g, curve_at(d.b).b);
}

// 1 for the colours skin has, whatever its depth.
fn skin(c: vec3f) -> f32 {
  let cb = dot(c, vec3f(-0.169, -0.331, 0.5));
  let cr = dot(c, vec3f(0.5, -0.419, -0.081));
  return smoothstep(0.03, 0.06, cr) * (1.0 - smoothstep(0.17, 0.22, cr))
    * smoothstep(-0.24, -0.19, cb) * (1.0 - smoothstep(-0.02, 0.01, cb));
}

// Averages neighbours of nearly the same colour, so edges stay.
fn smoothed(uv: vec2f, c: vec4f) -> vec4f {
  let k = skin(c.rgb / max(c.a, 0.0001)) * u.more.y;
  if (k <= 0.0) { return c; }
  let aspect = u.rect.z / max(u.rect.w, 1.0);
  var sum = c;
  var w = 1.0;
  for (var i = 0; i < 28; i++) {
    let an = f32(i) * 2.39996;
    let r = 0.014 * sqrt((f32(i) + 0.5) / 28.0);
    let s = fetch(uv + vec2f(cos(an) / aspect, sin(an)) * r);
    let d = distance(s.rgb, c.rgb) / 0.11;
    let g = exp(-d * d);
    sum += s * g;
    w += g;
  }
  return mix(c, sum / w, k * 0.9);
}

fn saturate_by(c: vec3f, s: f32) -> vec3f { return mix(vec3f(dot(c, LUMA)), c, s); }

// Noise without corners, 0 to 1.
fn cloud(p: vec2f) -> f32 {
  let i = floor(p);
  let f = p - i;
  let g = f * f * (3.0 - 2.0 * f);
  return mix(mix(hash(i), hash(i + vec2f(1.0, 0.0)), g.x), mix(hash(i + vec2f(0.0, 1.0)), hash(i + 1.0), g.x), g.y);
}

// Things laid over the picture: paper, lights, rain, a frame.
fn lit(fx: i32, uv: vec2f, c: vec3f, a: f32, t: f32) -> vec3f {
  let q = uv * vec2f(u.rect.z / max(u.rect.w, 1.0), 1.0);
  var light = vec3f(0.0);
  switch fx {
    case 30 { // paper: fibres, creases and faded edges
      let grain = cloud(q * 420.0) * 0.5 + cloud(q * vec2f(60.0, 210.0)) * 0.5;
      let bend = abs(cloud(q * 3.1 + 7.0) - 0.5) + 0.35 * abs(cloud(q * 7.3) - 0.5);
      let crease = 1.0 - smoothstep(0.0, 0.03, bend);
      let paper = vec3f(0.97, 0.94, 0.87) * (0.84 + 0.2 * grain) - crease * 0.14;
      let soft = mix(vec3f(0.12, 0.10, 0.09), vec3f(0.97), c);
      let rim = smoothstep(0.0, 0.05, min(min(uv.x, 1.0 - uv.x), min(uv.y, 1.0 - uv.y)) + 0.02 * grain);
      return mix(c, mix(vec3f(0.93, 0.90, 0.82), soft * paper, rim), a);
    }
    case 31, 34 { // round lights out of focus, or small ones that wander and glow
      let small = fx == 34;
      for (var i = 0; i < 3; i++) {
        let z = f32(i);
        let n = select(2.2 + z * 1.1, 4.0 + z * 2.0, small);
        let p = q * n + vec2f(t * 0.05 * (z + 1.0), -t * 0.09) + z * 5.3;
        let cell = floor(p);
        let r = vec2f(hash(cell + z * 17.0), hash(cell + z * 31.0));
        let sway = select(vec2f(0.0), 0.12 * vec2f(sin(t * 1.1 + r.x * 9.0), cos(t * 0.9 + r.y * 9.0)), small);
        let d = distance(p - cell, 0.3 + 0.4 * r + sway);
        let on = step(r.x, 0.62) * (0.55 + 0.45 * sin(t * (0.6 + r.y * 1.6) + r.x * 6.28));
        let size = 0.12 + 0.13 * r.y;
        let disc = (1.0 - smoothstep(size - 0.02, size, d)) * (0.55 + 0.45 * smoothstep(size * 0.6, size, d));
        let shape = select(disc * 0.95, exp(-d * d * 520.0) * 1.4 + exp(-d * d * 60.0) * 0.35, small);
        light += select(mix(vec3f(1.0, 0.62, 0.3), vec3f(0.55, 0.7, 1.0), r.y), vec3f(0.95, 0.9, 0.35), small) * shape * on;
      }
    }
    case 32 { // the sun behind the upper left corner
      let d = q - vec2f(-0.08, -0.12);
      let an = atan2(d.y, d.x);
      let ray = cloud(vec2f(an * 9.0, t * 0.22)) * 0.6 + cloud(vec2f(an * 23.0 + 4.0, t * 0.31)) * 0.4;
      light = vec3f(1.0, 0.86, 0.6) * (smoothstep(0.35, 0.85, ray) * exp(-length(d) * 0.85) * 0.85 + exp(-dot(d, d) * 5.0) * 0.6);
    }
    case 33 { // three depths of falling rain
      for (var i = 0; i < 3; i++) {
        let z = f32(i);
        var p = q * vec2f(46.0 + z * 34.0, 3.0 + z * 1.3);
        p.x += p.y * 1.3;
        let lane = floor(p.x);
        p.y -= t * (5.5 + 2.5 * hash(vec2f(lane, z))) + hash(vec2f(lane, z + 9.0)) * 40.0;
        let r = hash(vec2f(lane, floor(p.y)) + z * 7.0);
        let f = fract(p);
        light += vec3f(0.62, 0.7, 0.8) * step(r, 0.45) * (1.0 - smoothstep(0.03, 0.2, abs(f.x - 0.5))) * smoothstep(0.0, 0.5, f.y) * (1.0 - smoothstep(0.55, 0.62, f.y)) * (0.75 - 0.2 * z);
      }
      return mix(c, c * vec3f(0.78, 0.85, 0.95), a * 0.5) + (1.0 - c) * light * min(a * 1.3, 1.0);
    }
    case 35 { // an instant photo: white around, more of it below
      let k = 0.02 + 0.09 * a;
      let shape = u.rect.z / max(u.rect.w, 1.0);
      let d = min(min(q.x - k, shape - k - q.x), min(q.y - k, 1.0 - k * 2.4 - q.y));
      let paper = vec3f(0.96, 0.95, 0.92) * (0.97 + 0.04 * cloud(q * 300.0));
      return mix(paper * (1.0 - 0.18 * smoothstep(-0.012, 0.0, d)), c, smoothstep(-0.001, 0.001, d));
    }
    default { return c; }
  }
  return 1.0 - (1.0 - c) * (1.0 - clamp(light * a * 1.3, vec3f(0.0), vec3f(1.0)));
}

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
    case 9 { return saturate_by(c, 0.8) * vec3f(0.92, 1.03, 0.98) + vec3f(0.0, 0.04, 0.03); }
    case 10 { return mix(c, vec3f(l), 0.2) * vec3f(1.06, 0.93, 0.97) + vec3f(0.05, 0.01, 0.03); }
    case 11 { return pow(c, vec3f(0.9, 1.0, 1.35)) * vec3f(1.06, 1.0, 0.8); }
    case 12 { return mix(vec3f(0.02, 0.05, 0.16), vec3f(0.92, 0.97, 1.0), saturate_by(c, 0.55)); }
    case 13 { return saturate_by(c, 0.85) * 0.78 + vec3f(0.07, 0.075, 0.09); }
    case 14 { let k = clamp((l - 0.5) * 1.5 + 0.5, 0.0, 1.0); return mix(c, vec3f(k), 0.75) * vec3f(0.97, 1.0, 1.04); }
    case 15 { return saturate_by(pow(c, vec3f(1.2)), 1.15) * vec3f(1.04, 0.92, 1.02) + vec3f(0.02, 0.0, 0.03); }
    case 16 { let k = mix(c, vec3f(l), 0.45); return clamp((k - 0.5) * 1.45 + 0.56, vec3f(0.0), vec3f(1.0)); }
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

// Distance to the edge of the drawn shape; less than 0 inside.
fn drawn(p: vec2f, size: f32) -> f32 {
  let n = min(i32(u.mixer[3].w), 32);
  let k = u.rect.zw / max(min(u.rect.z, u.rect.w), 1.0) * size;
  var d = 1000.0;
  var side = 1.0;
  var b = u.corners[(n - 1) / 2];
  var last = select(b.xy, b.zw, (n - 1) % 2 == 1) * k;
  for (var i = 0; i < n; i++) {
    b = u.corners[i / 2];
    let c = select(b.xy, b.zw, i % 2 == 1) * k;
    let e = last - c;
    let w = p - c;
    d = min(d, length(w - e * clamp(dot(w, e) / max(dot(e, e), 0.000001), 0.0, 1.0)));
    if ((c.y > p.y) != (last.y > p.y) && p.x < e.x * (p.y - c.y) / e.y + c.x) { side = -side; }
    last = c;
  }
  return d * side;
}

fn mask_alpha(uv: vec2f) -> f32 {
  if (PLAIN) { return 1.0; }
  let kind = i32(u.mask.x);
  if (kind == 0) { return 1.0; }
  let k = min(u.rect.z, u.rect.w);
  let o = (uv * 2.0 - 1.0 - u.place.xy) * u.rect.zw / max(k, 1.0);
  let p = vec2f(o.x * u.place.z + o.y * u.place.w, o.y * u.place.z - o.x * u.place.w);
  let s = max(u.mask.y, 0.001);
  var d = 0.0;
  switch kind {
    case 1 { d = length(p) - s; }
    case 2 { let q = abs(p) - vec2f(s * u.rect.z / k, s * u.rect.w / k); d = max(q.x, q.y); }
    case 3 { d = abs(p.y) - s; }
    case 4 { d = heart(p / (s * 1.6)) * s * 1.6; }
    case 6 { d = drawn(p, s * 2.0); }
    default { d = star(p / s) * s; }
  }
  let f = max(u.mask.z, 1.5 / max(k, 1.0));
  let m = 1.0 - smoothstep(-f, f, d);
  return select(m, 1.0 - m, u.mask.w > 0.5);
}

@fragment fn fs_layer(in: Vs) -> @location(0) vec4f {
  let d = in.uv * u.canvas.xy - u.rect.xy;
  let local = vec2f(d.x * u.rot.x + d.y * u.rot.y, d.y * u.rot.x - d.x * u.rot.y);
  var uv = local / (u.rect.zw * 2.0) + 0.5;
  var size = u.rect.zw * 2.0; // of the picture, in the pixels around this place
  if (u.plane[0].w > 0.5) {
    let q = u.plane[0].xyz * d.x + u.plane[1].xyz * d.y + u.plane[2].xyz;
    if (q.z <= 0.0) { return vec4f(0.0); }
    uv = q.xy / q.z;
    let across = (u.plane[0].xy - uv * u.plane[0].z) / q.z;
    let down = (u.plane[1].xy - uv * u.plane[1].z) / q.z;
    size = 1.0 / max(sqrt(across * across + down * down), vec2f(0.00001));
  }
  // Anti-aliased edge of the cropped rectangle, in pixels.
  let lo = (uv - u.crop.xy) * size;
  let hi = (1.0 - u.crop.zw - uv) * size;
  let within = min(lo, hi);
  var inside = min(within.x, within.y);
  let box = (1.0 - u.crop.xy - u.crop.zw) * size;
  let bend = u.rows[1].w * 0.5 * min(box.x, box.y);
  if (all(within < vec2f(bend))) { inside = min(inside, bend - length(vec2f(bend) - within)); }
  let edge = clamp(inside + 0.5, 0.0, 1.0);
  if (edge <= 0.0) { return vec4f(0.0); }

  var s = effect_sample(uv);
  if (!PLAIN && u.more.y > 0.0) { s = smoothed(uv, s); }
  if (!PLAIN && u.more.x > 0.0) {
    // A fixed part of the picture, so preview and export agree.
    let e = vec2f(min(u.canvas.x, u.canvas.y) / 900.0) / (u.rect.zw * 2.0);
    var near = vec4f(0.0);
    for (var i = 0; i < 4; i++) {
      near += fetch(uv + e * select(1.0, -1.0, i % 2 == 1) * vec2f(f32(i < 2), f32(i > 1)));
    }
    s = vec4f(clamp(s.rgb + (s.rgb - near.rgb / 4.0) * u.more.x * 2.5, vec3f(0.0), vec3f(s.a * select(1.0, 2.06, DEEP))), s.a);
  }
  var a = s.a;
  var c = s.rgb / max(a, 0.0001);
  let light = beyond(c);
  c /= light;

  if (!PLAIN && u.adj2.w >= 0.0) {
    let cc = c - dot(c, LUMA);
    let kc = u.key.rgb - dot(u.key.rgb, LUMA);
    let r = u.adj2.w * 0.9;
    a *= smoothstep(r * 0.6, r * 0.6 + 0.12 + u.keying.x * 0.5, distance(cc, kc));
    if (u.key.g > max(u.key.r, u.key.b)) { c.g = mix(c.g, min(c.g, max(c.r, c.b)), u.keying.y); }
    if (u.key.b > max(u.key.r, u.key.g)) { c.b = mix(c.b, min(c.b, max(c.r, c.g)), u.keying.y); }
  }

  let fx = select(i32(u.flip.z), 0, PLAIN);
  let amt = u.flip.w;
  let t = u.canvas.z;
  if (fx == 5) { c *= 1.0 - amt * 0.6 * step(0.5, fract(uv.y * 110.0 + t * 1.5)); }
  if (fx == 6) { let n = floor(mix(24.0, 3.0, sqrt(amt))); c = floor(c * n + 0.5) / n; }
  if (fx == 7) { c = mix(c, 1.0 - c, min(amt * 2.0, 1.0)); }
  if (fx == 11) { c = mix(c, vec3f(1.0), amt * step(0.82, fract(t * 2.0))); } // under 3 flashes a second

  if (!PLAIN && fx == 17) { // old film: brown, scratched and dusty
    let n = floor(t * 12.0);
    let l = dot(c, LUMA);
    c = mix(c, vec3f(l) * vec3f(1.05, 0.93, 0.74) + 0.03, amt);
    let line = abs(uv.x - hash(vec2f(n, 3.0)));
    c += amt * 0.35 * (1.0 - smoothstep(0.0, 0.0015, line)) * step(0.4, hash(vec2f(n, 4.0)));
    let dust = distance(uv, vec2f(hash(vec2f(n, 5.0)), hash(vec2f(n, 6.0))));
    c -= amt * 0.6 * (1.0 - smoothstep(0.003, 0.007, dust));
    c *= 1.0 - amt * 0.06 * hash(vec2f(n, 7.0));
  }
  if (fx == 18) {
    let l = smoothstep(0.05, 0.95, dot(c, LUMA));
    c = mix(c, mix(vec3f(0.16, 0.05, 0.42), vec3f(1.0, 0.78, 0.36), l), amt);
  }
  if (!PLAIN && fx == 19) {
    let size = mix(0.006, 0.022, amt);
    let q = (uv - 0.5) * vec2f(u.rect.z / u.rect.w, 1.0) / size;
    let r = vec2f(q.x + q.y, q.y - q.x) * 0.7071;
    let d = length(fract(r) - 0.5);
    let l = clamp(dot(c, LUMA), 0.0, 1.0);
    let ink = 1.0 - smoothstep(-0.12, 0.12, d - 0.72 * sqrt(1.0 - l));
    c = mix(c, mix(min(c * 1.25 + 0.15, vec3f(1.0)), c * 0.3, ink), min(amt * 2.5, 1.0));
  }

  if (!PLAIN && fx == 22) { // light leak: warm light drifts in from the edges
    let q = uv + vec2f(sin(t * 0.7) * 0.2, cos(t * 0.5) * 0.15);
    let one = exp(-dot(q - vec2f(0.0, 0.2), q - vec2f(0.0, 0.2)) * 4.0);
    let two = exp(-dot(q - vec2f(1.05, 0.9), q - vec2f(1.05, 0.9)) * 5.0) * (0.7 + 0.3 * sin(t * 1.3));
    let light = (vec3f(1.0, 0.42, 0.12) * one + vec3f(1.0, 0.25, 0.4) * two) * amt * 1.3;
    c = 1.0 - (1.0 - clamp(c, vec3f(0.0), vec3f(1.0))) * (1.0 - clamp(light, vec3f(0.0), vec3f(1.0)));
  }
  if (!PLAIN && fx == 24) { // snow
    let shape = vec2f(u.rect.z / u.rect.w, 1.0);
    for (var i = 1; i <= 4; i++) {
      let z = f32(i);
      let n = 5.0 + z * 4.0;
      var q = uv * shape * n;
      q.y -= t * (2.6 - z * 0.3);
      q.x += sin(t * 0.8 + z * 2.0 + q.y * 0.3) * 0.5;
      let cell = floor(q);
      let turn = vec2f(hash(cell + z * 13.0), hash(cell + z * 29.0));
      let d = distance(fract(q), 0.25 + 0.5 * turn);
      c = mix(c, vec3f(1.0), (1.0 - smoothstep(0.05, 0.16, d)) * step(turn.x, amt) * (1.1 - z * 0.18));
    }
  }

  if (!PLAIN && fx > 29) { c = lit(fx, uv, clamp(c, vec3f(0.0), vec3f(1.0)), amt, t); }

  var tinted = c;
  if (!PLAIN) { tinted = filtered(c, i32(u.adj2.y)); }
  c = mix(c, clamp(tinted, vec3f(0.0), vec3f(1.0)), u.adj2.z);
  c += u.adj0.x * 0.5;
  c = (c - 0.5) * (1.0 + u.adj0.y * select(0.8, 1.2, u.adj0.y > 0.0)) + 0.5;
  let l = clamp(dot(c, LUMA), 0.0, 1.0);
  c += u.adj1.y * 0.35 * l * l + u.adj1.z * 0.35 * (1.0 - l) * (1.0 - l);
  c = saturate_by(c, 1.0 + u.adj0.z * select(1.0, 1.5, u.adj0.z > 0.0));
  if (!PLAIN && u.more.w > 0.5) { c = curved(c); }
  if (!PLAIN && u.wheels[0].w > 0.5) {
    let v = clamp(dot(c, LUMA), 0.0, 1.0);
    c += u.wheels[0].rgb * (1.0 - v) * (1.0 - v) + u.wheels[1].rgb * 2.0 * v * (1.0 - v) + u.wheels[2].rgb * v * v;
  }
  if (!PLAIN && u.more.z > 0.5) { c = mixed(c); }
  c += vec3f(0.12, 0.0, -0.12) * u.adj0.w + vec3f(0.06, -0.10, 0.06) * u.adj1.x;
  if (!PLAIN && u.mixer[0].w > 0.0) { c = mix(c, looked(c), u.mixer[0].w); }
  c *= 1.0 - u.adj1.w * smoothstep(0.35, 1.0, length((uv - 0.5) * 1.3));
  c += (hash(floor(in.uv * u.canvas.xy) + fract(t * 7.13) * 911.0) - 0.5) * u.adj2.x * 0.4;

  a *= edge * mask_alpha(uv) * u.rot.w;
  return vec4f(clamp(c, vec3f(0.0), vec3f(1.0)) * light * a, a);
}

struct Blur { step: vec4f }  // texel step x, y
@group(0) @binding(0) var<uniform> b: Blur;

// As it is, for a window of the system.
@fragment fn fs_show(in: Vs) -> @location(0) vec4f {
  return vec4f(textureSampleLevel(src, smp, in.uv, 0.0).rgb, 1.0);
}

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

struct Dress {
  how: vec4f,   // how far the line reaches, how dark the shadow is, how far that is moved; in pixels
  color: vec4f, // of the line; w: canvas width
  size: vec4f,  // canvas height
}
@group(0) @binding(0) var<uniform> dress: Dress;
@group(0) @binding(3) var shade: texture_2d<f32>;

// A line around whatever is there, and its shadow beneath both.
@fragment fn fs_dress(in: Vs) -> @location(0) vec4f {
  let s = textureSampleLevel(src, smp, in.uv, 0.0);
  if (s.a > 0.999) { return s; }
  let dot1 = 1.0 / vec2f(dress.color.w, dress.size.x);
  var most = s.a;
  if (dress.how.x > 0.0) {
    for (var i = 0; i < 72; i++) {
      // Three rings, so that thin things are not missed; the smallest finds most.
      let ring = select(select(0.33, 0.67, i > 11), 1.0, i > 31);
      let an = f32(i) * select(select(0.5235988, 0.3141593, i > 11), 0.1570796, i > 31);
      most = max(most, textureSampleLevel(src, smp, in.uv + vec2f(cos(an), sin(an)) * dress.how.x * ring * dot1, 0.0).a);
      if (most > 0.999) { break; }
    }
  }
  let c = vec4f(s.rgb + dress.color.rgb * (most - s.a), most);
  let dark = textureSampleLevel(shade, smp, in.uv - dress.how.zw * dot1, 0.0).a * dress.how.y;
  return vec4f(c.rgb, c.a + dark * (1.0 - c.a));
}

struct Smear {
  half: array<vec4f, 3>, // where a pixel was halfway through the exposure, and at its end: columns
  end: array<vec4f, 3>,  // w of the first: canvas width and height
}
@group(0) @binding(0) var<uniform> way: Smear;

// What passes a pixel while the shutter is open.
@fragment fn fs_smear(in: Vs) -> @location(0) vec4f {
  let size = vec2f(way.half[0].w, way.half[1].w);
  let q = in.uv * size;
  let a = way.half[0].xyz * q.x + way.half[1].xyz * q.y + way.half[2].xyz;
  let b = way.end[0].xyz * q.x + way.end[1].xyz * q.y + way.end[2].xyz;
  if (a.z < 0.0001 || b.z < 0.0001) { return textureSampleLevel(src, smp, in.uv, 0.0); }
  let m = a.xy / a.z;
  let e = b.xy / b.z;
  let n = clamp(i32(ceil((distance(q, m) + distance(m, e)) / 2.0)), 1, 48);
  var sum = vec4f(0.0);
  for (var i = 0; i < n; i++) {
    let s = (f32(i) + 0.5) / f32(n) * select(1.0, 0.0, n == 1);
    let p = q + s * (4.0 * m - 3.0 * q - e) + s * s * 2.0 * (q + e - 2.0 * m);
    sum += textureSampleLevel(src, smp, p / size, 0.0);
  }
  return sum / f32(n);
}

// Upright and without the people, whose colours must not run into what is behind them. What was
// taken out stays out: that is done here too.
@fragment fn fs_behind(in: Vs) -> @location(0) vec4f {
  var uv = in.uv;
  let away = 1.0 - smoothstep(0.2, 0.6, person(uv));
  let turns = i32(u.rot.z);
  if (turns == 1) { uv = vec2f(uv.y, 1.0 - uv.x); }
  if (turns == 2) { uv = 1.0 - uv; }
  if (turns == 3) { uv = vec2f(1.0 - uv.y, uv.x); }
  var s = textureSampleLevel(src, smp, uv, 0.0);
  if (u.behind[2].x > 0.0) { s = without(s, (in.uv - 0.5) * vec2f(u.canvas.w, 1.0)); }
  return vec4f(s.rgb / max(s.a, 0.0001), 1.0) * (away * s.a + 0.003);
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
    case 10 { return over(pick(true, uv + vec2f(1.0 - e, 0.0)), pick(false, uv)); }
    case 11 { return over(pick(true, uv + vec2f(0.0, 1.0 - e)), pick(false, uv)); }
    case 12 { return mix(pick(false, uv), pick(true, uv), 1.0 - smoothstep(e * 1.04 - 0.04, e * 1.04, uv.y)); }
    case 13 { return select(pick(false, uv), pick(true, uv), fract(uv.x * 9.0) < e); }
    case 14 {
      let an = fract(atan2(uv.x - 0.5, 0.5 - uv.y) / 6.28318 + 1.0);
      return mix(pick(false, uv), pick(true, uv), 1.0 - smoothstep(e * 1.02 - 0.02, e * 1.02, an));
    }
    case 15 {
      let k = 1.0 - abs(p * 2.0 - 1.0);
      let n = vec2f(max(mix(120.0, 10.0, sqrt(k)), 1.0)) * vec2f(m.a.w, 1.0);
      let q = select((floor(uv * n) + 0.5) / n, uv, k < 0.02);
      return mix(pick(false, q), pick(true, q), smoothstep(0.35, 0.65, p));
    }
    case 16 {
      let q = (uv - 0.5) * vec2f(m.a.w, 1.0);
      let r = length(q);
      let d = q / max(r, 0.001) * sin(r * 40.0 - p * 18.0) * 0.03 * (1.0 - abs(p * 2.0 - 1.0));
      let at = clamp(uv + d, vec2f(0.0), vec2f(1.0));
      return mix(pick(false, at), pick(true, at), e);
    }
    case 17 {
      let n = vec2f(floor(9.0 * m.a.w + 0.5), 9.0);
      let turn = hash(floor(uv * n) + 3.0);
      return mix(pick(false, uv), pick(true, uv), smoothstep(turn * 0.8, turn * 0.8 + 0.2, p));
    }
    case 18 {
      let q = (uv - 0.5) * vec2f(m.a.w, 1.0) * 2.0;
      let s = e * (1.0 + m.a.w) * 2.2 + 0.0001;
      return mix(pick(false, uv), pick(true, uv), 1.0 - smoothstep(-0.01, 0.01, heart(q / s) * s));
    }
    case 19 { return mix(pick(false, uv), pick(true, uv), 1.0 - smoothstep(e * 1.04 - 0.04, e * 1.04, (uv.x + uv.y) / 2.0)); }
    case 20 { // two halves open like doors
      let d = vec2f(select(-e, e, uv.x < 0.5) * 0.5, 0.0);
      return select(pick(true, uv), pick(false, uv + d), abs(uv.x - 0.5) > e * 0.5);
    }
    case 21 {
      let k = 1.0 - abs(p * 2.0 - 1.0);
      let c = pick(p >= 0.5, (uv - 0.5) * (1.0 - 0.12 * k) + 0.5);
      return vec4f(min(c.rgb * (1.0 + 2.5 * k * k) + k * k * k * 0.8 * c.a, vec3f(c.a)), c.a);
    }
    case 22 { // strips slide in from both sides
      let way = select(-1.0, 1.0, fract(uv.y * 4.0) < 0.5);
      return over(pick(true, uv + vec2f((1.0 - e) * way, 0.0)), pick(false, uv - vec2f(e * way, 0.0)));
    }
    case 23 { // the old picture runs down
      let late = hash(vec2f(floor(uv.x * 60.0), 1.0)) * 0.35;
      let d = max(p * 1.35 - late, 0.0);
      return over(pick(false, uv - vec2f(0.0, d * d)), pick(true, uv));
    }
    case 24 { // a fast turn of the camera
      let k = 1.0 - abs(p * 2.0 - 1.0);
      let first = p < 0.5;
      let at = select(e - 1.0, e, first);
      var sum = vec4f(0.0);
      for (var i = 0; i < 12; i++) {
        let x = uv.x + at + (f32(i) / 11.0 - 0.5) * k * 0.35;
        sum += pick(!first, vec2f(1.0 - abs(fract(x / 2.0) * 2.0 - 1.0), uv.y));
      }
      return sum / 12.0;
    }
    case 25 {
      let k = 1.0 - abs(p * 2.0 - 1.0);
      let beat = floor(p * 14.0);
      let part = floor(uv * vec2f(5.0, 16.0));
      let d = vec2f((hash(part + beat) - 0.5) * 0.35 * k * step(0.45, hash(part.yy + beat * 3.0)), 0.0);
      let to = hash(part + beat * 7.0) < p;
      let s = vec2f(0.015 * k, 0.0);
      let l = pick(to, clamp(uv + d - s, vec2f(0.0), vec2f(1.0)));
      let c = pick(to, clamp(uv + d, vec2f(0.0), vec2f(1.0)));
      let r = pick(to, clamp(uv + d + s, vec2f(0.0), vec2f(1.0)));
      return vec4f(l.r, c.g, r.b, max(c.a, max(l.a, r.a)));
    }
    case 26 { // the old picture burns away
      let q = uv * vec2f(m.a.w, 1.0);
      let n = cloud(q * 4.0 + 3.0) * 0.6 + cloud(q * 13.0) * 0.28 + cloud(q * 40.0) * 0.12;
      let d = n - (p * 1.3 - 0.15);
      let c = mix(pick(true, uv), pick(false, uv), step(0.0, d));
      let hot = (1.0 - smoothstep(0.0, 0.07, abs(d))) * smoothstep(0.0, 0.06, p) * (1.0 - smoothstep(0.94, 1.0, p));
      let char = select(1.0, smoothstep(0.0, 0.12, d), d > 0.0 && p > 0.0);
      return vec4f(min(c.rgb * char + vec3f(1.0, 0.42, 0.08) * hot * c.a * 1.2, vec3f(c.a)), c.a);
    }
    case 27 { // a page turns to the left
      let fold = 1.0 - e * 1.25;
      let x = uv.x + (uv.y - 0.5) * 0.18 * (1.0 - e);
      let d = x - fold;
      if (d <= 0.0) {
        let dark = 1.0 - 0.35 * exp(d * 26.0) * (1.0 - e);
        let c = pick(false, uv);
        // Its back lies over what is left of it.
        let back = fold * 2.0 - x;
        if (-d < 0.12 * (1.0 - abs(e * 2.0 - 1.0)) + 0.0001 && back < 1.0) {
          let b = pick(false, vec2f(back, uv.y));
          return vec4f(mix(b.rgb, vec3f(0.92) * b.a, 0.75) * (0.75 - d * 2.0), b.a);
        }
        return vec4f(c.rgb * dark, c.a);
      }
      let c = pick(true, uv);
      return vec4f(c.rgb * (1.0 - 0.45 * exp(-d * 14.0) * (1.0 - e)), c.a);
    }
    case 28 { // three pictures of a film strip run past
      let at = uv.y + e * 3.0;
      let i = floor(at);
      let y = at - i;
      let c = pick(i32(i) % 2 == 1, vec2f(uv.x, y));
      let gap = step(0.012, min(y, 1.0 - y));
      return vec4f(c.rgb * select(gap, 1.0, p <= 0.0 || p >= 1.0), c.a);
    }
    case 29 {
      let q = (uv - 0.5) * vec2f(m.a.w, 1.0) * 2.0;
      let an = atan2(q.x, -q.y) + e * 1.2;
      let part = abs(fract(an / 1.256637 + 0.5) - 0.5) * 1.256637;
      // The edge from an outer tip to the inner corner beside it.
      let r = 0.42 / (0.42 * cos(part) + sin(part) * 1.24);
      let s = e * (1.0 + m.a.w) * 2.9 + 0.0001;
      return mix(pick(false, uv), pick(true, uv), 1.0 - smoothstep(-0.01, 0.01, length(q) - r * s));
    }
    case 30 { // a warm light sweeps across and leaves the new picture
      let x = (uv.x + uv.y * 0.35) / 1.35 - (p * 1.8 - 0.4);
      let c = mix(pick(true, uv), pick(false, uv), smoothstep(-0.12, 0.12, x));
      let k = exp(-x * x * 22.0) * smoothstep(0.0, 0.1, p) * (1.0 - smoothstep(0.9, 1.0, p));
      let light = vec3f(1.0, 0.72, 0.38) * k * 1.15;
      return vec4f(c.a - (c.a - c.rgb) * (1.0 - clamp(light, vec3f(0.0), vec3f(1.0))), c.a);
    }
    case 31 { // one pushes the other flat
      if (uv.x < e) { return pick(true, vec2f(uv.x / max(e, 0.001), uv.y)); }
      return pick(false, vec2f((uv.x - e) / max(1.0 - e, 0.001), uv.y));
    }
    case 32 { // blades close and open
      let first = p < 0.5;
      let open = abs(p * 2.0 - 1.0);
      let q = (uv - 0.5) * vec2f(m.a.w, 1.0) * 2.0;
      let turn = (1.0 - open) * 1.2;
      var d = 0.0;
      for (var i = 0; i < 6; i++) {
        let an = f32(i) * 1.047198 + turn;
        d = max(d, dot(q, vec2f(cos(an), sin(an))));
      }
      let far = open * (1.0 + m.a.w) * 1.05;
      let c = pick(!first, uv);
      return vec4f(c.rgb * (1.0 - smoothstep(far - 0.01, far + 0.01, d) * step(open, 0.999)), c.a);
    }
    case 33 { // small squares turn over one after another
      let n = vec2f(floor(6.0 * m.a.w + 0.5), 6.0);
      let cell = floor(uv * n);
      let k = clamp(p * 2.2 - (cell.x / n.x + cell.y / n.y) * 0.6, 0.0, 1.0);
      let wide = abs(cos(k * 3.14159));
      let f = (fract(uv * n) - 0.5) / vec2f(max(wide, 0.001), 1.0) + 0.5;
      if (f.x < 0.0 || f.x > 1.0) { return vec4f(0.0, 0.0, 0.0, 1.0); }
      let c = pick(k >= 0.5, (cell + f) / n);
      return vec4f(c.rgb * (0.55 + 0.45 * wide), c.a);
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
    case 8 { return (1.0 - 2.0 * s) * b0 * b0 + 2.0 * s * b0; }
    case 9 { return select(1.0 - 2.0 * (1.0 - b0) * (1.0 - s), 2.0 * b0 * s, s < vec3f(0.5)); }
    case 10 { return min(b0 / max(1.0 - s, vec3f(0.001)), vec3f(1.0)); }
    case 11 { return 1.0 - min((1.0 - b0) / max(s, vec3f(0.001)), vec3f(1.0)); }
    case 12 { return b0 + s - 2.0 * b0 * s; }
    case 13 { return max(b0 - s, vec3f(0.0)); }
    default { return s; }
  }
}

@fragment fn fs_comp(in: Vs) -> @location(0) vec4f {
  // Joined clips are put on nothing, everything else on a full background.
  let film = textureSampleLevel(base, smp, in.uv, 0.0);
  let under = film.rgb / max(film.a, 0.0001);
  var top = vec4f(0.0);
  if (PLAIN || m.a.x < -0.5) { top = textureSampleLevel(src, smp, in.uv, 0.0); } else { top = transition(in.uv); }
  let full = top.a + film.a * (1.0 - top.a);
  if (PLAIN || i32(m.a.z) == 0) { return vec4f(top.rgb + film.rgb * (1.0 - top.a), full); }
  if (i32(m.a.z) == 14) { return film * top.a; }
  if (i32(m.a.z) == 15) { return film * (1.0 - top.a); }
  let s = top.rgb / max(top.a, 0.0001);
  let a = beyond(under);
  let b = beyond(s);
  return vec4f(mix(film.rgb, mix(s, blend(under / a, s / b) * max(a, b), film.a), top.a), full);
}

// BT.2020 colours in hybrid log-gamma, for a display of 1000 nits with white at 203.
@fragment fn fs_hlg(in: Vs) -> @location(0) vec4f {
  let e = textureSampleLevel(src, smp, in.uv, 0.0).rgb;
  let c = pow(max(e, vec3f(0.0)), vec3f(2.2)) * 0.203;
  let d = vec3f(
    dot(c, vec3f(0.6274, 0.3293, 0.0433)),
    dot(c, vec3f(0.0691, 0.9195, 0.0114)),
    dot(c, vec3f(0.0164, 0.0880, 0.8956)));
  let y = max(dot(d, vec3f(0.2627, 0.678, 0.0593)), 0.000001);
  let l = clamp(d * pow(y, -1.0 / 6.0), vec3f(0.0), vec3f(1.0));
  let high = 0.17883277 * log(max(12.0 * l - 0.28466892, vec3f(0.0001))) + 0.55991073;
  return vec4f(clamp(select(high, sqrt(3.0 * l), l <= vec3f(1.0 / 12.0)), vec3f(0.0), vec3f(1.0)), 1.0);
}

// Light up to the brightest fits a screen that only knows ordinary white, which becomes grey.
@fragment fn fs_dim(in: Vs) -> @location(0) vec4f {
  return vec4f(clamp(textureSampleLevel(src, smp, in.uv, 0.0).rgb / 2.0638, vec3f(0.0), vec3f(1.0)), 1.0);
}

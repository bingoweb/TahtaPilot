// The light of the scene. The page's parts come in as shapes (parcalar.ts); this file gives them relief and lights
// them the way a photographer would: one large soft window up and to the left, a dim fill from the other side, and
// the light the lamps themselves throw on what stands round them.
//
// One pass takes one point of the window and one position inside the pixel; the passes are added up, so shadows are
// soft and every edge smooth, as in a photograph. Two rules keep the panel from ever flashing:
// - only the parts that changed are lit again, each for itself, and shown when they have enough passes in them;
// - what a page scrolls lies on sheets of its own (sahne.ts) that are lit beforehand and go along with the page.
import metal from './doku/metal-renk.webp'
import metalFace from './doku/metal-yuzey.webp'
import leather from './doku/deri-renk.webp'
import leatherFace from './doku/deri-yuzey.webp'
import plastic from './doku/plastik-renk.webp'
import plasticFace from './doku/plastik-yuzey.webp'
import type { Shape } from './parcalar.ts'

const SCANS = [leather, leatherFace, metal, metalFace, plastic, plasticFace]
const FLOATS = 28
/** How far a lamp's light reaches, and a part's shadow, in page pixels. */
const REACH = 64, SHADOW = 28
const SAMPLES = 28
/** Pixels times passes one frame can bear. */
const FRAME = 1.3e6
const CLIP = 'if (page.x < vClip.x || page.y < vClip.y || page.x > vClip.z || page.y > vClip.w) discard;'

const SHAPE_VERTEX = `#version 300 es
layout(location=0) in vec2 corner;
layout(location=1) in vec4 box;      // x, y, w, h in page pixels
layout(location=2) in vec4 form;     // corner radius, bevel, height, material (-1: one colour)
layout(location=3) in vec4 paint;    // colour, roughness
layout(location=4) in vec4 stuff;    // metal, coat, glow, pixels a tile covers
layout(location=5) in vec4 clip;
layout(location=6) in vec4 cut;      // profile of the edge, sides or teeth, dish, turn
layout(location=7) in vec4 place;    // where the scan starts, centre the part is turned about
uniform vec2 view, jitter; uniform float scale, grow, count, heart;
out vec2 at; out vec2 page;
flat out vec4 vBox, vForm, vPaint, vStuff, vClip, vCut, vPlace;
void main() {
  vec2 middle = box.xy + 0.5 * box.zw;
  float c = cos(cut.w), s = sin(cut.w);
  // The heart of a part is what hides all that lies under it: inside its edge and its round corners.
  vec2 size = heart > 0.5 ? (cut.y > 0.0 ? vec2(0.0) : max(box.zw - 2.0 * (form.y + 1.0 + 0.3 * min(form.x, 0.5 * min(box.z, box.w))), 0.0)) : box.zw + 2.0 * grow;
  at = (corner - 0.5) * size;
  page = place.zw + mat2(c, s, -s, c) * (middle + at - place.zw);
  vBox = box; vForm = form; vPaint = paint; vStuff = stuff; vClip = clip; vCut = cut; vPlace = place;
  gl_Position = vec4((page * scale + jitter) / view * 2.0 - 1.0, 1.0 - 2.0 * float(gl_InstanceID + 1) / (count + 1.0), 1.0); gl_Position.y = -gl_Position.y;
}`

/** Says only that a part is there, so that what it hides need not be painted. */
const HEART_FRAGMENT = `#version 300 es
precision highp float;
in vec2 page; flat in vec4 vClip;
void main() { ${CLIP} }`

const DISTANCE = `
float distanceTo(vec2 p, vec2 half_, float radius) {
  float r = min(radius, min(half_.x, half_.y));
  vec2 q = abs(p) - half_ + r;
  return length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - r;
}`

const SHAPE_FRAGMENT = `#version 300 es
precision highp float; precision highp sampler2DArray;
in vec2 at; in vec2 page;
flat in vec4 vBox, vForm, vPaint, vStuff, vClip, vCut, vPlace;
uniform sampler2DArray scans; uniform float scale;
layout(location=0) out vec4 colour;
layout(location=1) out vec4 face;
layout(location=2) out vec4 height;
layout(location=3) out vec4 kind;
${DISTANCE}
void main() {
  ${CLIP}
  vec2 half_ = 0.5 * vBox.zw;
  float d = distanceTo(at, half_, vForm.x);
  if (vCut.y > 0.0) {
    float a = atan(at.y, at.x);
    if (vCut.y < 7.0) { float w = 6.28318 / vCut.y; d = cos(floor(0.5 + a / w) * w - a) * length(at) - half_.x; }
    else d += 0.55 * (0.5 + 0.5 * cos(a * vCut.y)) ;
  }
  float cover = clamp(0.5 - d * scale, 0.0, 1.0);
  if (cover <= 0.0) discard;
  float t = clamp(-d / max(vForm.y, 0.4), 0.0, 1.0);
  // The edge: rounded over, a soft swell, or a straight chamfer.
  float rise = vCut.x < 0.5 ? sqrt(1.0 - (1.0 - t) * (1.0 - t)) : vCut.x < 1.5 ? smoothstep(0.0, 1.0, t) : t;
  // A cap is hollowed for the finger, a lens is domed.
  float r2 = clamp(dot(at / half_, at / half_) * 0.5, 0.0, 1.0);
  float high = vForm.z - vCut.z * (1.0 - r2);
  vec3 c = vPaint.rgb; vec3 f = vec3(0.5, 0.5, vPaint.a);
  if (vForm.w >= 0.0) {
    vec2 uv = (page - vPlace.xy) / vStuff.w;
    c *= texture(scans, vec3(uv, vForm.w * 2.0), -0.6).r;
    vec3 s = texture(scans, vec3(uv, vForm.w * 2.0 + 1.0), -0.6).rgb;
    f = vec3(s.rg, clamp(s.b + vPaint.a, 0.04, 1.0));
  }
  colour = vec4(c, cover); face = vec4(f, cover);
  height = vec4(vec3(high), rise * cover);
  kind = vec4(vStuff.rgb, cover);
}`

/** What a lit lamp, a lit groove or a lit mark throws on the parts round it. */
const HALO_FRAGMENT = `#version 300 es
precision highp float;
in vec2 at; in vec2 page;
flat in vec4 vBox, vForm, vPaint, vStuff, vClip, vCut, vPlace;
out vec4 light;
${DISTANCE}
void main() {
  ${CLIP}
  float d = max(distanceTo(at, 0.5 * vBox.zw, vForm.x), 0.0);
  float far = 1.0 + d * d / 46.0;
  float end = clamp(1.0 - d / ${REACH - 14}.0, 0.0, 1.0);
  float size = clamp(min(vBox.z, vBox.w) / 8.0, 0.25, 1.0);
  light = vec4(pow(vPaint.rgb, vec3(2.2)) * vStuff.b * size * end / (far * sqrt(far)), 0.0);
}`

const FLAT_VERTEX = `#version 300 es
layout(location=0) in vec2 corner;
out vec2 uv;
void main() { uv = corner; gl_Position = vec4(corner * 2.0 - 1.0, 0.0, 1.0); }`

const LIGHT_FRAGMENT = `#version 300 es
precision highp float;
in vec2 uv; out vec4 lit;
uniform sampler2D colours, faces, heights, kinds, halos; uniform vec2 view, whole; uniform vec2 origin, pane; uniform float scale, turn, fall; uniform vec3 lamp;
// The textures are as large as the largest sheet: past the end of this one lies what another sheet left there.
vec2 own(vec2 p) { return clamp(p, vec2(0.5), view - 0.5) / whole; }
float h(vec2 p) { return texture(heights, own(p)).r; }
vec3 glowAt(vec2 p) { return texture(halos, own(p)).rgb; }
float ggx(vec3 n, vec3 t, vec3 b, vec3 m, float at, float ab) {
  float x = dot(m, t) / at, y = dot(m, b) / ab, z = max(dot(m, n), 0.0), k = x * x + y * y + z * z;
  return 1.0 / (3.14159 * at * ab * k * k);
}
void main() {
  vec2 p = uv * view;
  vec2 spot = p / whole;
  vec3 c = texture(colours, spot).rgb, f = texture(faces, spot).rgb, k = texture(kinds, spot).rgb;
  float here = h(p), e = scale;
  vec2 slope = vec2(h(p + vec2(e, 0.0)) - h(p - vec2(e, 0.0)), h(p + vec2(0.0, e)) - h(p - vec2(0.0, e))) / 2.0;
  vec3 shape = normalize(vec3(-slope, 1.0));
  vec2 grain = f.rg * 2.0 - 1.0;
  float brushed = step(0.2, k.r);
  vec3 n = normalize(shape + vec3(grain * mix(1.0, 0.5, brushed), 0.0));
  // Where this point stands in the window. A long page does not grow darker for ever: its foot is lit as the window's is.
  vec2 stand = origin + p;
  if (fall > 0.5) stand.y = pane.y * exp((stand.y - pane.y) / pane.y);
  vec3 v = normalize(vec3((0.5 - stand / pane) * vec2(pane.x / pane.y, 1.0) * 0.5, 1.0));
  vec3 to = lamp - vec3(stand, 0.0);
  float reach = min(1.25, 1.18 * lamp.z * lamp.z / dot(to, to) + 0.36);
  vec3 sun = normalize(to);
  // What stands between this point and this point of the window.
  vec2 way = normalize(sun.xy); float climb = sun.z / length(sun.xy), shade = 0.0, t = 0.8 + 0.5 * turn;
  for (int i = 0; i < 12; i++) {
    shade = max(shade, clamp((h(p + way * t * e) - here - t * climb) * 1.4, 0.0, 1.0));
    t *= 1.36;
  }
  // Corners and the feet of raised parts see less of the room.
  float near = 0.0;
  for (int i = 0; i < 6; i++) {
    float a = (float(i) + turn) * 6.28318 / 6.0 + turn * 9.0, r = mix(1.5, 20.0, fract(turn * 7.0 + float(i) * 0.382));
    near += clamp((h(p + vec2(cos(a), sin(a)) * r * e) - here) / r - 0.06, 0.0, 1.0);
  }
  float open = 1.0 - 0.85 * clamp(near / (0.5 * 6.0), 0.0, 1.0);
  vec3 base = pow(c, vec3(2.2));
  float metal = k.r, coat = k.g, glow = k.b, rough = clamp(f.b, 0.08, 1.0);
  float nl = max(dot(n, sun), 0.0) * (1.0 - shade) * reach, nv = max(dot(n, v), 0.001);
  vec3 half_ = normalize(sun + v), f0 = mix(vec3(0.04), base, metal);
  vec3 fres = f0 + (1.0 - f0) * pow(1.0 - nv, 5.0);
  // Brushing runs from left to right, so its highlight is drawn out upwards.
  float a = rough * rough;
  vec3 tangent = normalize(vec3(1.0, 0.0, -n.x)), across = cross(n, tangent);
  float d = ggx(n, tangent, across, half_, a * mix(1.0, 0.62, brushed), min(a * mix(1.0, 1.9, brushed), 1.0));
  vec3 r = reflect(-v, n);
  vec3 room = mix(vec3(0.030, 0.032, 0.036), vec3(0.17, 0.175, 0.19), smoothstep(-0.5, 0.9, r.y - 0.4 * r.x));
  float fill = max(dot(n, normalize(vec3(0.72, -0.42, 0.42))), 0.0);
  vec3 spec = fres * (room * open + min(d, 12.0) * nl * 0.62 + 0.10 * pow(fill, 6.0) * open);
  vec3 body = base * (1.0 - metal) * (vec3(0.20, 0.21, 0.23) * open + vec3(1.62, 1.63, 1.65) * nl + vec3(0.10, 0.11, 0.13) * fill * open);
  // The lamps' own light, from where it comes.
  vec3 halo = glowAt(p); float much = halo.r + halo.g + halo.b;
  if (much > 0.003) {
    vec3 gx = glowAt(p + vec2(2.0 * e, 0.0)) - glowAt(p - vec2(2.0 * e, 0.0)), gy = glowAt(p + vec2(0.0, 2.0 * e)) - glowAt(p - vec2(0.0, 2.0 * e));
    vec3 from = normalize(vec3(vec2(gx.r + gx.g + gx.b, gy.r + gy.g + gy.b) / much * 2.4, 0.55));
    body += (base * (1.0 - 0.5 * metal) + 0.02) * halo * (0.7 + 3.0 * max(dot(n, from), 0.0)) * open;
  }
  // Glass over a window or a lens: a thin second skin.
  vec3 mirror = reflect(-v, shape);
  float skin = coat * (0.04 + 0.96 * pow(1.0 - max(dot(shape, v), 0.0), 5.0));
  vec3 glass = skin * (vec3(0.10, 0.105, 0.115) * (0.4 + smoothstep(-0.3, 0.7, mirror.y - mirror.x)) + 0.5 * pow(max(dot(shape, half_), 0.0), 60.0) * (1.0 - shade)) * open;
  vec3 sum = (body + spec) * (1.0 - skin) + glass + base * glow * 3.6;
  sum = sum * (2.51 * sum + 0.03) / (sum * (2.43 * sum + 0.59) + 0.14);
  lit = vec4(clamp(sum, 0.0, 1.0), 1.0);
}`

/** The exposure divided by its passes, for the page: from the head down, in the page's gamma. */
const SHOW_FRAGMENT = `#version 300 es
precision highp float;
in vec2 uv; out vec4 seen;
uniform sampler2D exposure; uniform int high;
void main() {
  ivec2 at = ivec2(gl_FragCoord.xy);
  vec4 sum = texelFetch(exposure, ivec2(at.x, high - 1 - at.y), 0);
  float noise = fract(sin(dot(gl_FragCoord.xy, vec2(12.9898, 78.233))) * 43758.5453);
  seen = vec4(pow(sum.rgb / max(sum.a, 1.0), vec3(1.0 / 2.2)) + (noise - 0.5) / 255.0, 1.0);
}`

type Uniforms = (name: string) => WebGLUniformLocation | null

function program(gl: WebGL2RenderingContext, vertex: string, fragment: string): [WebGLProgram, Uniforms] {
  const made = gl.createProgram()
  for (const [type, source] of [[gl.VERTEX_SHADER, vertex], [gl.FRAGMENT_SHADER, fragment]] as const) {
    const shader = gl.createShader(type)
    if (!shader) throw new Error('no shader')
    gl.shaderSource(shader, source)
    gl.compileShader(shader)
    if (!gl.getShaderParameter(shader, gl.COMPILE_STATUS) && !gl.isContextLost()) throw new Error(gl.getShaderInfoLog(shader) ?? 'shader')
    gl.attachShader(made, shader)
  }
  gl.linkProgram(made)
  if (!gl.getProgramParameter(made, gl.LINK_STATUS) && !gl.isContextLost()) throw new Error(gl.getProgramInfoLog(made) ?? 'program')
  const places = new Map<string, WebGLUniformLocation | null>()
  return [made, (name) => {
    if (!places.has(name)) places.set(name, gl.getUniformLocation(made, name))
    return places.get(name) ?? null
  }]
}

async function picture(url: string): Promise<ImageBitmap> {
  const image = new Image()
  image.src = url
  await image.decode()
  return createImageBitmap(image, { premultiplyAlpha: 'none', colorSpaceConversion: 'none' })
}

export interface Region { x0: number, y0: number, x1: number, y1: number }
const meet = (a: Region, b: Region): boolean => a.x0 < b.x1 && b.x0 < a.x1 && a.y0 < b.y1 && b.y0 < a.y1

/** Regions that touch become one, so that nothing is lit twice; those that lie apart stay apart. */
export function gather(regions: Iterable<Region>): Region[] {
  const apart: Region[] = []
  for (let one of regions) {
    for (let i = apart.findIndex((r) => meet(r, one)); i >= 0; i = apart.findIndex((r) => meet(r, one))) {
      const [r] = apart.splice(i, 1) as [Region]
      one = { x0: Math.min(r.x0, one.x0), y0: Math.min(r.y0, one.y0), x1: Math.max(r.x1, one.x1), y1: Math.max(r.y1, one.y1) }
    }
    apart.push(one)
  }
  return apart
}

/** Where two layouts of the scene differ, with room for shadow and light round each place. */
export function changed(before: Map<string, Shape>, after: Map<string, Shape>): Region[] {
  const found: Region[] = []
  for (const [from, other] of [[before, after], [after, before]] as const) {
    for (const [key, s] of from) {
      if (other.has(key)) continue
      // A turned part stays inside the circle its far end draws round its centre.
      const far = s.turn ? Math.hypot(s.x + s.w / 2 - s.aboutX, s.y + s.h / 2 - s.aboutY) + Math.max(s.w, s.h) : 0
      const box = far ? { x0: s.aboutX - far, y0: s.aboutY - far, x1: s.aboutX + far, y1: s.aboutY + far } : { x0: s.x, y0: s.y, x1: s.x + s.w, y1: s.y + s.h }
      const seen = { x0: Math.max(box.x0, s.clip[0]), y0: Math.max(box.y0, s.clip[1]), x1: Math.min(box.x1, s.clip[2]), y1: Math.min(box.y1, s.clip[3]) }
      const round = s.glow > 0 ? REACH : SHADOW
      if (seen.x1 > seen.x0 && seen.y1 > seen.y0) found.push({ x0: seen.x0 - round, y0: seen.y0 - round, x1: seen.x1 + round, y1: seen.y1 + round })
    }
  }
  return gather(found)
}

/** How a change is shown: a small one a frame later with more passes; at once what moves in step or has no picture yet (an empty sheet is black). */
export function pace(pixels: number, blank: boolean, inStep: boolean): { least: number, atOnce: boolean } {
  const small = !blank && !inStep && pixels * 8 < FRAME * 1.6
  return small ? { least: 8, atOnce: false } : { least: 4, atOnce: true }
}

const row = (s: Shape): number[] => [s.x, s.y, s.w, s.h, s.radius, s.bevel, s.height, s.scan, ...s.colour, s.rough, s.metal, s.coat, s.glow, s.tile, ...s.clip, s.profile, s.sides, s.dish, s.turn, s.anchorX, s.anchorY, s.aboutX, s.aboutY]

/** Where a sheet lies. All in page pixels. */
export interface Lie {
  width: number, height: number
  /** So much more of the scene is lit round the sheet, for the shadows and light that fall into it. */
  pad: number
  /** Its place in the pane the window light falls on, and the size of that pane. */
  x: number, y: number, across: number, down: number
  /** A page longer than the window: the light falls off more and more slowly. */
  long: boolean
  /** It is in view now; if not, it can wait. */
  seen: boolean
  /** Half as many points each way: while the window is being pulled larger or smaller. */
  coarse: boolean
}
/** One picture of a part of the scene, lying in the page. */
export interface Sheet {
  canvas: HTMLCanvasElement
  /** Lays the scene out; `inStep` when words move with it and must not run ahead. */
  lay: (parts: Shape[], lie: Lie, inStep: boolean) => void
  drop: () => void
}
export interface Light {
  /** The card's own canvas: it says when the card takes the scene away. */
  card: HTMLCanvasElement
  sheet: () => Sheet | undefined
  /** Does one frame's work; false when every sheet is finished. */
  work: () => boolean
}

export async function light(): Promise<Light | undefined> {
  const card = document.createElement('canvas')
  card.width = card.height = 1
  const gl = card.getContext('webgl2', { alpha: false, antialias: false, powerPreference: 'high-performance' })
  if (!gl?.getExtension('EXT_color_buffer_float')) return undefined
  const pictures = await Promise.all(SCANS.map(picture))
  const [shapes, shapeAt] = program(gl, SHAPE_VERTEX, SHAPE_FRAGMENT), [halo, haloAt] = program(gl, SHAPE_VERTEX, HALO_FRAGMENT)
  const [hearts, heartAt] = program(gl, SHAPE_VERTEX, HEART_FRAGMENT)
  const [lighting, lightAt] = program(gl, FLAT_VERTEX, LIGHT_FRAGMENT), [show, showAt] = program(gl, FLAT_VERTEX, SHOW_FRAGMENT)

  gl.activeTexture(gl.TEXTURE0)
  gl.bindTexture(gl.TEXTURE_2D_ARRAY, gl.createTexture())
  gl.texStorage3D(gl.TEXTURE_2D_ARRAY, 11, gl.RGBA8, 1024, 1024, pictures.length)
  for (const [i, scan] of pictures.entries()) gl.texSubImage3D(gl.TEXTURE_2D_ARRAY, 0, 0, 0, i, 1024, 1024, 1, gl.RGBA, gl.UNSIGNED_BYTE, scan)
  for (const scan of pictures) scan.close()
  gl.generateMipmap(gl.TEXTURE_2D_ARRAY)
  gl.texParameteri(gl.TEXTURE_2D_ARRAY, gl.TEXTURE_MIN_FILTER, gl.LINEAR_MIPMAP_LINEAR)

  const quad = gl.createBuffer(), each = gl.createBuffer(), layout = gl.createVertexArray()
  gl.bindVertexArray(layout)
  gl.bindBuffer(gl.ARRAY_BUFFER, quad)
  gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([0, 0, 1, 0, 0, 1, 1, 1]), gl.STATIC_DRAW)
  gl.enableVertexAttribArray(0)
  gl.vertexAttribPointer(0, 2, gl.FLOAT, false, 0, 0)
  gl.bindBuffer(gl.ARRAY_BUFFER, each)
  for (let i = 0; i < 7; i++) {
    gl.enableVertexAttribArray(i + 1)
    gl.vertexAttribPointer(i + 1, 4, gl.FLOAT, false, FLOATS * 4, i * 16)
    gl.vertexAttribDivisor(i + 1, 1)
  }

  // Units 1–4: colour, face, height, kind; 5: the lamps' light; 6: the exposure; 7: the picture for the page.
  // All sheets are lit on this one table, one after the other.
  const BYTE = [gl.RGBA8, gl.RGBA, gl.UNSIGNED_BYTE] as const, HALF = [gl.RGBA16F, gl.RGBA, gl.HALF_FLOAT] as const
  const FORMATS = [BYTE, BYTE, [gl.R16F, gl.RED, gl.HALF_FLOAT], BYTE, HALF, HALF, BYTE] as const
  const layers = FORMATS.map(() => gl.createTexture())
  const relief = gl.createFramebuffer(), lamps = gl.createFramebuffer(), exposure = gl.createFramebuffer(), seen = gl.createFramebuffer(), order = gl.createRenderbuffer()
  let width = 0, height = 0
  const room = (wide: number, high: number): void => {
    if (wide <= width && high <= height) return
    width = Math.max(width, wide); height = Math.max(height, high)
    for (const [i, [inside, format, type]] of FORMATS.entries()) {
      gl.activeTexture(gl.TEXTURE1 + i)
      gl.bindTexture(gl.TEXTURE_2D, layers[i]!)
      gl.texImage2D(gl.TEXTURE_2D, 0, inside, width, height, 0, format, type, null)
      // Heights between two pixels are read in between: a shadow has no steps.
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR)
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR)
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE)
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE)
      gl.bindFramebuffer(gl.FRAMEBUFFER, [relief, relief, relief, relief, lamps, exposure, seen][i]!)
      gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0 + (i < 4 ? i : 0), gl.TEXTURE_2D, layers[i]!, 0)
    }
    gl.bindRenderbuffer(gl.RENDERBUFFER, order)
    gl.renderbufferStorage(gl.RENDERBUFFER, gl.DEPTH_COMPONENT24, width, height)
    gl.bindFramebuffer(gl.FRAMEBUFFER, relief)
    gl.framebufferRenderbuffer(gl.FRAMEBUFFER, gl.DEPTH_ATTACHMENT, gl.RENDERBUFFER, order)
  }

  interface Own {
    canvas: HTMLCanvasElement, paper: CanvasRenderingContext2D, lie: Lie, scale: number
    /** With the room round it, in the card's pixels. */
    wide: number, high: number
    now: Map<string, Shape>, rows: Float32Array, count: number, glowing: number
    /** Not shown yet as they are now; shown, but not with all their passes. */
    raw: Region[], fair: Region[], blank: boolean
  }
  const sheets = new Set<Own>()
  let onTable: Own | undefined
  /** The one long exposure under way. */
  let job: { own: Own, regions: Region[], pass: number } | undefined
  /** Pictures the card is still handing over, oldest first. */
  let reads: { own: Own, x: number, y: number, wide: number, high: number, buffer: WebGLBuffer, done: WebGLSync }[] = []

  type Cut = [x: number, y: number, wide: number, high: number]
  /** The card's pixels of a region, from the foot up, with `more` page pixels round it. */
  const cut = (own: Own, r: Region, more = 0): Cut => {
    const { scale, wide, high, lie: { pad } } = own
    const x = Math.max(0, Math.floor((r.x0 + pad - more) * scale)), y = Math.max(0, Math.floor(high - (r.y1 + pad + more) * scale))
    return [x, y, Math.max(0, Math.min(wide, Math.ceil((r.x1 + pad + more) * scale)) - x), Math.max(0, Math.min(high, Math.ceil(high - (r.y0 + pad - more) * scale)) - y)]
  }
  const area = (own: Own, regions: Region[]): number => regions.reduce((sum, r) => sum + (r.x1 - r.x0) * (r.y1 - r.y0), 1) * own.scale * own.scale
  const flat = (): void => { gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4) }
  /** Points the attributes at the row the next drawing starts from. */
  const from = (first: number): void => {
    for (let i = 0; i < 7; i++) gl.vertexAttribPointer(i + 1, 4, gl.FLOAT, false, FLOATS * 4, first * FLOATS * 4 + i * 16)
  }

  /** Starts an exposure of these regions. */
  const begin = (own: Own, regions: Region[]): void => {
    room(own.wide, own.high)
    gl.bindVertexArray(layout)
    gl.bindBuffer(gl.ARRAY_BUFFER, each)
    if (onTable !== own) gl.bufferData(gl.ARRAY_BUFFER, own.rows, gl.DYNAMIC_DRAW)
    onTable = own
    gl.enable(gl.SCISSOR_TEST)
    gl.viewport(0, 0, own.wide, own.high)
    gl.enable(gl.BLEND)
    gl.blendFunc(gl.ONE, gl.ONE)
    gl.useProgram(halo)
    gl.uniform2f(haloAt('view'), own.wide, own.high)
    gl.uniform2f(haloAt('jitter'), 0, 0)
    gl.uniform1f(haloAt('scale'), own.scale)
    gl.uniform1f(haloAt('count'), own.glowing)
    gl.uniform1f(haloAt('grow'), REACH)
    from(own.count)
    for (const r of regions) {
      gl.scissor(...cut(own, r, 4))
      gl.bindFramebuffer(gl.FRAMEBUFFER, exposure)
      gl.clearBufferfv(gl.COLOR, 0, [0, 0, 0, 0])
      gl.bindFramebuffer(gl.FRAMEBUFFER, lamps)
      gl.clearBufferfv(gl.COLOR, 0, [0, 0, 0, 0])
      gl.drawArraysInstanced(gl.TRIANGLE_STRIP, 0, 4, own.glowing)
    }
    from(0)
  }

  const once = (own: Own, regions: Region[], i: number): void => {
    const { wide, high, scale, count, lie } = own
    // Every pass stands elsewhere in the pixel and takes another point of the window, evenly spread.
    const spread = (by: number): number => (0.5 + i * by) % 1
    const jitter = [spread(0.754878) - 0.5, spread(0.56984) - 0.5] as const
    gl.bindVertexArray(layout)
    gl.viewport(0, 0, wide, high)
    gl.bindFramebuffer(gl.FRAMEBUFFER, relief)
    gl.drawBuffers([gl.COLOR_ATTACHMENT0, gl.COLOR_ATTACHMENT1, gl.COLOR_ATTACHMENT2, gl.COLOR_ATTACHMENT3])
    for (const [made, at] of [[hearts, heartAt], [shapes, shapeAt]] as const) {
      gl.useProgram(made)
      gl.uniform2f(at('view'), wide, high)
      gl.uniform2f(at('jitter'), ...jitter)
      gl.uniform1f(at('scale'), scale)
      gl.uniform1f(at('count'), count)
    }
    gl.uniform1f(shapeAt('grow'), 1)
    gl.uniform1i(shapeAt('scans'), 0)
    gl.enable(gl.DEPTH_TEST)
    gl.depthFunc(gl.LEQUAL)
    for (const r of regions) {
      gl.scissor(...cut(own, r, 40))
      gl.disable(gl.BLEND)
      gl.clearBufferfv(gl.COLOR, 0, [0, 0, 0, 1])
      gl.clearBufferfv(gl.COLOR, 1, [0.5, 0.5, 0.6, 1])
      gl.clearBufferfv(gl.COLOR, 2, [0, 0, 0, 1])
      gl.clearBufferfv(gl.COLOR, 3, [0, 0, 0, 1])
      gl.depthMask(true)
      gl.clearBufferfv(gl.DEPTH, 0, [1])
      gl.useProgram(hearts)
      gl.uniform1f(heartAt('heart'), 1)
      gl.colorMask(false, false, false, false)
      gl.drawArraysInstanced(gl.TRIANGLE_STRIP, 0, 4, count)
      gl.colorMask(true, true, true, true)
      gl.depthMask(false)
      gl.enable(gl.BLEND)
      gl.blendFuncSeparate(gl.SRC_ALPHA, gl.ONE_MINUS_SRC_ALPHA, gl.ONE, gl.ONE)
      gl.useProgram(shapes)
      gl.drawArraysInstanced(gl.TRIANGLE_STRIP, 0, 4, count)
    }
    gl.disable(gl.DEPTH_TEST)

    gl.bindFramebuffer(gl.FRAMEBUFFER, exposure)
    gl.blendFunc(gl.ONE, gl.ONE)
    gl.useProgram(lighting)
    for (const [unit, name] of ['colours', 'faces', 'heights', 'kinds', 'halos'].entries()) gl.uniform1i(lightAt(name), unit + 1)
    const across = lie.across * scale, down = lie.down * scale
    gl.uniform2f(lightAt('view'), wide, high)
    gl.uniform2f(lightAt('whole'), width, height)
    gl.uniform2f(lightAt('pane'), across, down)
    gl.uniform2f(lightAt('origin'), (lie.x - lie.pad) * scale, down - (lie.y - lie.pad) * scale - high)
    gl.uniform1f(lightAt('fall'), lie.long ? 1 : 0)
    gl.uniform1f(lightAt('scale'), scale)
    gl.uniform1f(lightAt('turn'), spread(0.618034))
    // The window: wide, above the upper left corner, well in front of the panel.
    const far = Math.max(across, down), aside = spread(0.819173) - 0.5, up = spread(0.671044) - 0.5
    gl.uniform3f(lightAt('lamp'), across * 0.18 + aside * far * 0.42, down + far * 0.45 + up * far * 0.42, far * 0.8)
    for (const r of regions) { gl.scissor(...cut(own, r)); flat() }
  }

  const put = (own: Own, data: Uint8ClampedArray<ArrayBuffer>, x: number, y: number, wide: number, high: number): void => {
    const pad = Math.round(own.lie.pad * own.scale)
    if (!sheets.has(own)) return
    own.paper.putImageData(new ImageData(data, wide, high), x - pad, y - pad)
    if (wide >= own.canvas.width && high >= own.canvas.height) own.blank = false
  }
  /** Gives the page what the card has finished; with `all` it waits for the rest. */
  const collectReads = (all: boolean): void => {
    while (reads.length) {
      const [first] = reads as [typeof reads[number]]
      if (!all && gl.getSyncParameter(first.done, gl.SYNC_STATUS) !== gl.SIGNALED && !gl.isContextLost()) return
      const data = new Uint8ClampedArray(first.wide * first.high * 4)
      gl.bindBuffer(gl.PIXEL_PACK_BUFFER, first.buffer)
      gl.getBufferSubData(gl.PIXEL_PACK_BUFFER, 0, data)
      gl.bindBuffer(gl.PIXEL_PACK_BUFFER, null)
      gl.deleteBuffer(first.buffer)
      gl.deleteSync(first.done)
      reads.shift()
      put(first.own, data, first.x, first.y, first.wide, first.high)
    }
  }
  /** Hands the exposure to the page: in this frame, or when the card has it ready, without holding the page up. */
  const hand = (own: Own, regions: Region[], atOnce: boolean): void => {
    gl.disable(gl.BLEND)
    gl.bindFramebuffer(gl.FRAMEBUFFER, seen)
    gl.useProgram(show)
    gl.uniform1i(showAt('exposure'), 6)
    gl.uniform1i(showAt('high'), own.high)
    const boxes = regions.map((r) => cut(own, r)).filter(([, , w, h]) => w && h).map(([x, y, w, h]) => [x, own.high - y - h, w, h] as const)
    for (const box of boxes) { gl.scissor(...box); flat() }
    if (atOnce) collectReads(true)
    for (const [x, y, wide, high] of boxes) {
      if (atOnce) {
        const data = new Uint8ClampedArray(wide * high * 4)
        gl.readPixels(x, y, wide, high, gl.RGBA, gl.UNSIGNED_BYTE, data)
        put(own, data, x, y, wide, high)
        continue
      }
      const buffer = gl.createBuffer()
      gl.bindBuffer(gl.PIXEL_PACK_BUFFER, buffer)
      gl.bufferData(gl.PIXEL_PACK_BUFFER, wide * high * 4, gl.STREAM_READ)
      gl.readPixels(x, y, wide, high, gl.RGBA, gl.UNSIGNED_BYTE, 0)
      gl.bindBuffer(gl.PIXEL_PACK_BUFFER, null)
      const done = gl.fenceSync(gl.SYNC_GPU_COMMANDS_COMPLETE, 0)
      if (done) reads.push({ own, x, y, wide, high, buffer, done })
    }
    gl.flush()
  }
  /** Lights and shows regions within this frame, with as many passes as it can bear. */
  const shoot = (own: Own, regions: Region[], least: number, atOnce: boolean): void => {
    const passes = Math.min(SAMPLES, Math.max(least, Math.floor(FRAME / area(own, regions))))
    begin(own, regions)
    for (let i = 0; i < passes; i++) once(own, regions, i)
    hand(own, regions, atOnce)
    if (passes < SAMPLES) own.fair = gather([...own.fair, ...regions])
    // There is one table: a long exposure that lay on it starts over. What it shows meanwhile stays as it is.
    if (job) job.pass = 0
  }

  const sheet = (): Sheet | undefined => {
    const canvas = document.createElement('canvas')
    canvas.className = 'y-relief'
    canvas.setAttribute('aria-hidden', 'true')
    // The page shows plain pictures, not the card's canvas: that would be a layer of its own, and Windows draws the
    // letters above such a layer without ClearType. Every letter in the window would change whenever a key moved.
    const paper = canvas.getContext('2d', { alpha: false, willReadFrequently: true })
    if (!paper) return undefined
    const own: Own = { canvas, paper, lie: { width: 0, height: 0, pad: 0, x: 0, y: 0, across: 1, down: 1, long: false, seen: false, coarse: false }, scale: 0, wide: 0, high: 0, now: new Map(), rows: new Float32Array(), count: 0, glowing: 0, raw: [], fair: [], blank: true }
    sheets.add(own)
    return {
      canvas,
      lay: (parts, lie, inStep) => {
        const scale = Math.min(globalThis.devicePixelRatio || 1, 2) * (lie.coarse ? 0.5 : 1), old = own.lie
        const all = scale !== own.scale || (['width', 'height', 'pad', 'x', 'y', 'across', 'down', 'long'] as const).some((name) => lie[name] !== old[name])
        own.lie = lie
        if (all) {
          const wide = Math.max(1, Math.round(lie.width * scale)), high = Math.max(1, Math.round(lie.height * scale)), pad = Math.round(lie.pad * scale)
          if (canvas.width !== wide || canvas.height !== high) { canvas.width = wide; canvas.height = high; own.blank = true }
          own.scale = scale; own.wide = wide + 2 * pad; own.high = high + 2 * pad
        }
        // Two equal parts in one place are one part.
        const next = new Map(parts.map((s) => [row(s).map((n) => Math.round(n * 1000)).join(), s]))
        const whole = { x0: 0, y0: 0, x1: lie.width, y1: lie.height }
        const found = all ? [whole] : changed(own.now, next).map((r) => ({ x0: Math.max(r.x0, 0), y0: Math.max(r.y0, 0), x1: Math.min(r.x1, whole.x1), y1: Math.min(r.y1, whole.y1) })).filter((r) => r.x1 > r.x0 && r.y1 > r.y0)
        own.now = next
        if (found.length) {
          const { pad } = lie, glowing = parts.filter((s) => s.glow > 0)
          own.rows = new Float32Array([...parts, ...glowing].flatMap((s) => row(pad ? { ...s, x: s.x + pad, y: s.y + pad, clip: s.clip.map((n) => n + pad) as Shape['clip'], anchorX: s.anchorX + pad, anchorY: s.anchorY + pad, aboutX: s.aboutX + pad, aboutY: s.aboutY + pad } : s)))
          own.count = parts.length; own.glowing = glowing.length
          if (onTable === own) onTable = undefined
          if (job?.own === own) job.pass = 0
          own.raw = gather([...own.raw, ...found])
        }
        if (!lie.seen) return
        // Its first picture may still be on the way: it was lit before it came into view.
        if (!own.raw.length) { if (own.blank) collectReads(true); return }
        const regions = own.raw, { least, atOnce } = pace(area(own, regions), own.blank, inStep)
        own.raw = []
        shoot(own, regions, least, atOnce)
      },
      drop: () => {
        sheets.delete(own)
        canvas.remove()
        canvas.width = canvas.height = 0
        if (job?.own === own) job = undefined
        if (onTable === own) onTable = undefined
      },
    }
  }

  const work = (): boolean => {
    collectReads(false)
    // First every sheet near the view gets a fair picture, then one after the other gets its best.
    const waiting = [...sheets].find((own) => own.raw.length)
    if (waiting) {
      const regions = waiting.raw
      waiting.raw = []
      shoot(waiting, regions, 4, false)
      return true
    }
    if (!job) {
      const own = [...sheets].filter((s) => s.fair.length).toSorted((a, b) => Number(b.lie.seen) - Number(a.lie.seen))[0]
      if (own) { job = { own, regions: own.fair, pass: 0 }; own.fair = [] }
    }
    if (job) {
      const { own, regions } = job
      // What became fair again meanwhile belongs to this exposure too.
      if (!job.pass) { job.regions = gather([...regions, ...own.fair]); own.fair = []; begin(own, job.regions) }
      const most = Math.max(1, Math.floor(FRAME / 2 / area(own, job.regions)))
      for (let i = 0; i < most && job.pass < SAMPLES; i++) once(own, job.regions, job.pass++)
      gl.flush()
      if (job.pass >= SAMPLES) { hand(own, job.regions, false); job = undefined }
    }
    return !!job || reads.length > 0 || [...sheets].some((s) => s.raw.length || s.fair.length)
  }
  return { card, sheet, work }
}

// The panel is a real scene, lit while the program runs. Every part the page lays out (a plate, a key, a well,
// a fader) becomes a raised or sunk shape of a scanned material; a second pass lights the relief: a window at
// the upper left, shadows the parts throw on each other, the brushing of the metal, grain in the leather.
// The page keeps the words, digits and icons, and lies on top.
import metal from './doku/metal-renk.webp'
import metalFace from './doku/metal-yuzey.webp'
import blackLeather from './doku/siyah-deri-renk.webp'
import blackLeatherFace from './doku/siyah-deri-yuzey.webp'
import { type Shape, collect, HIDDEN } from './parcalar.ts'

const SCANS = [blackLeather, blackLeatherFace, metal, metalFace]
const FLOATS = 22

const SHAPE_VERTEX = `#version 300 es
layout(location=0) in vec2 corner;
layout(location=1) in vec4 box;      // x, y, w, h in page pixels
layout(location=2) in vec4 form;     // corner radius, bevel, height, material (-1: one colour)
layout(location=3) in vec4 paint;    // colour, roughness
layout(location=4) in vec4 stuff;    // metal, lacquer, glow, pixels a tile covers
layout(location=5) in vec4 clip;
layout(location=6) in vec2 anchor;
uniform vec2 view; uniform float scale;
out vec2 at; out vec2 page;
flat out vec4 vBox, vForm, vPaint, vStuff, vClip; flat out vec2 vAnchor;
void main() {
  vec2 grow = vec2(2.0);
  vec2 p = box.xy - grow + corner * (box.zw + 2.0 * grow);
  at = p - (box.xy + 0.5 * box.zw); page = p;
  vBox = box; vForm = form; vPaint = paint; vStuff = stuff; vClip = clip; vAnchor = anchor;
  gl_Position = vec4(p * scale / view * 2.0 - 1.0, 0.0, 1.0); gl_Position.y = -gl_Position.y;
}`

const SHAPE_FRAGMENT = `#version 300 es
precision highp float; precision highp sampler2DArray;
in vec2 at; in vec2 page;
flat in vec4 vBox, vForm, vPaint, vStuff, vClip; flat in vec2 vAnchor;
uniform sampler2DArray scans; uniform float scale;
layout(location=0) out vec4 colour;
layout(location=1) out vec4 face;
layout(location=2) out vec4 height;
layout(location=3) out vec4 kind;
void main() {
  if (page.x < vClip.x || page.y < vClip.y || page.x > vClip.z || page.y > vClip.w) discard;
  vec2 half_ = 0.5 * vBox.zw; float r = min(vForm.x, min(half_.x, half_.y));
  vec2 q = abs(at) - half_ + r;
  float d = (length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - r) * scale;
  float cover = clamp(0.5 - d, 0.0, 1.0);
  if (cover <= 0.0) discard;
  float rise = smoothstep(0.0, 1.0, clamp(-d / max(vForm.y * scale, 0.75), 0.0, 1.0));
  vec3 c = vPaint.rgb; vec3 f = vec3(0.5, 0.5, vPaint.a);
  if (vForm.w >= 0.0) {
    vec2 uv = (page - vAnchor) / vStuff.w;
    c *= texture(scans, vec3(uv, vForm.w * 2.0)).rgb;
    vec3 s = texture(scans, vec3(uv, vForm.w * 2.0 + 1.0)).rgb;
    f = vec3(s.rg, clamp(s.b + vPaint.a, 0.04, 1.0));
  }
  colour = vec4(c, cover); face = vec4(f, cover);
  height = vec4(vec3((vForm.z + 8.0) / 48.0), rise * cover);
  kind = vec4(vStuff.rgb, cover);
}`

const LIGHT_VERTEX = `#version 300 es
layout(location=0) in vec2 corner;
out vec2 uv;
void main() { uv = corner; gl_Position = vec4(corner * 2.0 - 1.0, 0.0, 1.0); }`

const LIGHT_FRAGMENT = `#version 300 es
precision highp float;
in vec2 uv; out vec4 lit;
uniform sampler2D colours, faces, heights, kinds; uniform vec2 view; uniform float scale;
float h(vec2 p) { return texture(heights, p / view).r * 48.0 - 8.0; }
// The room the panel stands in: a tall window up and to the left, a dim wall, a paler ceiling.
vec3 room(vec3 r, float rough) {
  vec3 window = normalize(vec3(-0.46, 0.62, 0.64));
  float soft = mix(0.03, 0.55, rough);
  float w = smoothstep(0.80 - soft, 0.94 + soft * 0.1, dot(r, window));
  float bars = mix(1.0, 0.72 + 0.28 * smoothstep(0.0, 0.03, abs(fract(r.x * 5.0 + 0.5) - 0.5) - 0.04), 1.0 - rough);
  vec3 wall = mix(vec3(0.024, 0.026, 0.029), vec3(0.11, 0.115, 0.125), smoothstep(-0.4, 0.9, r.y));
  return wall + vec3(0.95, 0.97, 1.0) * w * bars * mix(2.1, 0.55, rough);
}
float ggx(float nh, float a) { float a2 = a * a; float d = nh * nh * (a2 - 1.0) + 1.0; return a2 / (3.14159 * d * d); }
void main() {
  vec2 p = uv * view;
  vec4 c = texture(colours, p / view), f = texture(faces, p / view), k = texture(kinds, p / view);
  float here = h(p), e = scale;
  vec2 slope = vec2(h(p + vec2(e, 0.0)) - h(p - vec2(e, 0.0)), h(p + vec2(0.0, e)) - h(p - vec2(0.0, e))) / 2.0;
  vec3 shape = normalize(vec3(-slope.x, -slope.y, 1.0));
  vec2 grain = (f.rg * 2.0 - 1.0) * vec2(1.0, 1.0);
  vec3 n = normalize(shape + vec3(grain * 0.9, 0.0));
  vec3 v = normalize(vec3((0.5 - uv) * vec2(view.x / view.y, 1.0) * 0.55, 1.0));
  vec3 sun = normalize(vec3(-0.46, 0.62, 0.64));
  // What stands between this point and the window throws its shadow here.
  vec2 way = normalize(sun.xy); float climb = sun.z / length(sun.xy), shade = 0.0;
  for (int i = 1; i <= 16; i++) {
    float t = float(i) * 1.4;
    shade = max(shade, clamp((h(p + way * t * e) - here - t * climb) / 1.6, 0.0, 1.0) * (1.0 - float(i) / 22.0));
  }
  // Corners and the feet of raised parts get less of the room's light.
  float near = 0.0;
  for (int i = 0; i < 8; i++) {
    float a = float(i) * 0.7854;
    vec2 o = vec2(cos(a), sin(a));
    near += clamp((h(p + o * 3.0 * e) - here) / 5.0, 0.0, 1.0) + 0.6 * clamp((h(p + o * 8.0 * e) - here) / 9.0, 0.0, 1.0);
  }
  float open = 1.0 - 0.62 * clamp(near / 6.0, 0.0, 1.0);
  vec3 base = pow(c.rgb, vec3(2.2));
  float metal = k.r, coat = k.g, glow = k.b, rough = clamp(f.b, 0.045, 1.0);
  float nl = max(dot(n, sun), 0.0) * (1.0 - shade), nv = max(dot(n, v), 0.001);
  vec3 half_ = normalize(sun + v);
  vec3 f0 = mix(vec3(0.04), base, metal);
  vec3 fres = f0 + (1.0 - f0) * pow(1.0 - nv, 5.0);
  vec3 spec = fres * (room(reflect(-v, n), rough) * open * mix(0.5, 1.0, 1.0 - shade * 0.7) + 2.2 * ggx(max(dot(n, half_), 0.0), rough * rough) * nl * 0.25);
  vec3 body = base * (1.0 - metal) * (vec3(0.33, 0.34, 0.36) * open + vec3(1.74, 1.78, 1.84) * nl);
  // A clear coat: a second, smooth skin over a part that mirrors the window (unused by the matt panel).
  float sheen = coat * (0.04 + 0.96 * pow(1.0 - max(dot(shape, v), 0.0), 5.0));
  vec3 lacquer = sheen * (room(reflect(-v, shape), 0.06) * open * mix(0.45, 1.0, 1.0 - shade) + 1.5 * ggx(max(dot(shape, half_), 0.0), 0.012) * nl * 0.02);
  vec3 sum = (body + spec) * (1.0 - sheen) + lacquer + base * glow * 4.0;
  sum = sum * (2.51 * sum + 0.03) / (sum * (2.43 * sum + 0.59) + 0.14);
  float noise = fract(sin(dot(gl_FragCoord.xy, vec2(12.9898, 78.233))) * 43758.5453);
  lit = vec4(pow(clamp(sum, 0.0, 1.0), vec3(1.0 / 2.2)) + (noise - 0.5) / 255.0, 1.0);
}`

function program(gl: WebGL2RenderingContext, vertex: string, fragment: string): WebGLProgram {
  const made = gl.createProgram()
  for (const [type, source] of [[gl.VERTEX_SHADER, vertex], [gl.FRAGMENT_SHADER, fragment]] as const) {
    const shader = gl.createShader(type)
    if (!shader) throw new Error('no shader')
    gl.shaderSource(shader, source)
    gl.compileShader(shader)
    if (!gl.getShaderParameter(shader, gl.COMPILE_STATUS)) throw new Error(gl.getShaderInfoLog(shader) ?? 'shader')
    gl.attachShader(made, shader)
  }
  gl.linkProgram(made)
  if (!gl.getProgramParameter(made, gl.LINK_STATUS)) throw new Error(gl.getProgramInfoLog(made) ?? 'program')
  return made
}

async function picture(url: string): Promise<ImageBitmap> {
  const image = new Image()
  image.src = url
  await image.decode()
  return createImageBitmap(image, { premultiplyAlpha: 'none', colorSpaceConversion: 'none' })
}

/** Puts the scene behind the page. Without WebGL 2 the page keeps its drawn look. */
export async function install(): Promise<void> {
  const canvas = document.createElement('canvas')
  canvas.className = 'y-relief'
  canvas.setAttribute('aria-hidden', 'true')
  const gl = canvas.getContext('webgl2', { alpha: false, antialias: false, powerPreference: 'high-performance', preserveDrawingBuffer: true })
  if (!gl) return
  const scans = await Promise.all(SCANS.map(picture))
  const shapes = program(gl, SHAPE_VERTEX, SHAPE_FRAGMENT), light = program(gl, LIGHT_VERTEX, LIGHT_FRAGMENT)

  const array = gl.createTexture()
  gl.activeTexture(gl.TEXTURE4)
  gl.bindTexture(gl.TEXTURE_2D_ARRAY, array)
  gl.texStorage3D(gl.TEXTURE_2D_ARRAY, 11, gl.RGBA8, 1024, 1024, scans.length)
  for (const [i, scan] of scans.entries()) gl.texSubImage3D(gl.TEXTURE_2D_ARRAY, 0, 0, 0, i, 1024, 1024, 1, gl.RGBA, gl.UNSIGNED_BYTE, scan)
  gl.generateMipmap(gl.TEXTURE_2D_ARRAY)
  gl.texParameteri(gl.TEXTURE_2D_ARRAY, gl.TEXTURE_MIN_FILTER, gl.LINEAR_MIPMAP_LINEAR)

  const quad = gl.createBuffer(), each = gl.createBuffer(), layout = gl.createVertexArray()
  gl.bindVertexArray(layout)
  gl.bindBuffer(gl.ARRAY_BUFFER, quad)
  gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([0, 0, 1, 0, 0, 1, 1, 1]), gl.STATIC_DRAW)
  gl.enableVertexAttribArray(0)
  gl.vertexAttribPointer(0, 2, gl.FLOAT, false, 0, 0)
  gl.bindBuffer(gl.ARRAY_BUFFER, each)
  for (const [i, [size, offset]] of ([[4, 0], [4, 4], [4, 8], [4, 12], [4, 16], [2, 20]] as const).entries()) {
    gl.enableVertexAttribArray(i + 1)
    gl.vertexAttribPointer(i + 1, size, gl.FLOAT, false, FLOATS * 4, offset * 4)
    gl.vertexAttribDivisor(i + 1, 1)
  }

  const frame = gl.createFramebuffer()
  const layers = [0, 1, 2, 3].map(() => gl.createTexture())
  let width = 0, height = 0, scale = 1
  const fit = (): void => {
    scale = Math.min(globalThis.devicePixelRatio || 1, 2)
    const w = Math.max(1, Math.round(innerWidth * scale)), h = Math.max(1, Math.round(innerHeight * scale))
    if (w === width && h === height) return
    width = w; height = h; canvas.width = w; canvas.height = h
    gl.bindFramebuffer(gl.FRAMEBUFFER, frame)
    for (const [i, layer] of layers.entries()) {
      gl.activeTexture(gl.TEXTURE0 + i)
      gl.bindTexture(gl.TEXTURE_2D, layer)
      gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA8, w, h, 0, gl.RGBA, gl.UNSIGNED_BYTE, null)
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR)
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE)
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE)
      gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0 + i, gl.TEXTURE_2D, layer, 0)
    }
  }

  let last = ''
  const draw = (parts: Shape[]): void => {
    fit()
    const data = new Float32Array(parts.length * FLOATS)
    for (const [i, s] of parts.entries()) data.set([s.x, s.y, s.w, s.h, s.radius, s.bevel, s.height, s.scan, ...s.colour, s.rough, s.metal, s.coat, s.glow, s.tile, ...s.clip, s.anchorX, s.anchorY], i * FLOATS)
    const now = `${innerWidth}x${innerHeight}x${devicePixelRatio}:${data.join(',')}`
    if (now === last) return
    last = now
    gl.bindVertexArray(layout)
    gl.bindBuffer(gl.ARRAY_BUFFER, each)
    gl.bufferData(gl.ARRAY_BUFFER, data, gl.DYNAMIC_DRAW)
    gl.bindFramebuffer(gl.FRAMEBUFFER, frame)
    gl.drawBuffers([gl.COLOR_ATTACHMENT0, gl.COLOR_ATTACHMENT1, gl.COLOR_ATTACHMENT2, gl.COLOR_ATTACHMENT3])
    gl.viewport(0, 0, width, height)
    gl.disable(gl.BLEND)
    gl.clearBufferfv(gl.COLOR, 0, [0, 0, 0, 1])
    gl.clearBufferfv(gl.COLOR, 1, [0.5, 0.5, 0.6, 1])
    gl.clearBufferfv(gl.COLOR, 2, [8 / 48, 8 / 48, 8 / 48, 1])
    gl.clearBufferfv(gl.COLOR, 3, [0, 0, 0, 1])
    gl.enable(gl.BLEND)
    gl.blendFuncSeparate(gl.SRC_ALPHA, gl.ONE_MINUS_SRC_ALPHA, gl.ONE, gl.ONE)
    gl.useProgram(shapes)
    gl.uniform2f(gl.getUniformLocation(shapes, 'view'), width, height)
    gl.uniform1f(gl.getUniformLocation(shapes, 'scale'), scale)
    gl.uniform1i(gl.getUniformLocation(shapes, 'scans'), 4)
    gl.drawArraysInstanced(gl.TRIANGLE_STRIP, 0, 4, parts.length)
    gl.bindFramebuffer(gl.FRAMEBUFFER, null)
    gl.disable(gl.BLEND)
    gl.useProgram(light)
    for (const [i, name] of ['colours', 'faces', 'heights', 'kinds'].entries()) gl.uniform1i(gl.getUniformLocation(light, name), i)
    gl.uniform2f(gl.getUniformLocation(light, 'view'), width, height)
    gl.uniform1f(gl.getUniformLocation(light, 'scale'), scale)
    gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4)
  }

  document.body.prepend(canvas)
  const style = document.createElement('style')
  style.textContent = HIDDEN
  document.head.append(style)
  document.documentElement.classList.add('is-real')

  // The scene follows the page: whatever moves, appears or is pressed is laid out again on the next frame.
  let waiting = false, moving = false
  // Letters above a scene shown straight from the card are drawn without ClearType: the scene lies on a layer of
  // its own and Windows cannot know what colour is behind a letter. So once the scene has come to rest it is
  // kept as a picture, the page takes that picture as its own ground and the live scene steps aside; the moment
  // anything moves, the live scene is back.
  const root = document.documentElement
  let shown = '', kept = '', ground = ''
  let resting: ReturnType<typeof setTimeout> | 0 = 0
  // The scene a picture is being made of, and whether the card has taken the scene away.
  let taking = '', lost = false
  const rest = (): void => {
    const now = taking = shown
    canvas.toBlob((blob) => {
      if (!blob || lost || now !== shown) return
      const url = URL.createObjectURL(blob), image = new Image()
      image.src = url
      void image.decode().then(() => {
        if (lost || now !== shown) return URL.revokeObjectURL(url)
        root.style.background = `#15181B url(${url}) 0 0 / 100% 100% no-repeat`
        if (ground) URL.revokeObjectURL(ground)
        ground = url; kept = now
        // The live scene leaves only after the picture under it has been painted, or the panel would blink.
        requestAnimationFrame(() => requestAnimationFrame(() => { if (kept === shown) canvas.style.visibility = 'hidden' }))
      }, () => URL.revokeObjectURL(url))
    }, 'image/png')
  }
  const tick = (): void => {
    waiting = false
    if (lost) return
    const { parts, busy } = collect()
    const now = `${innerWidth}x${innerHeight}x${devicePixelRatio}:${JSON.stringify(parts)}`
    moving = busy
    if (busy) ask()
    if (now === shown && (now === kept || now === taking || resting)) return
    shown = now; taking = ''
    draw(parts)
    canvas.style.visibility = ''
    clearTimeout(resting)
    resting = busy ? 0 : setTimeout(() => { resting = 0; rest() }, 160)
  }
  const ask = (): void => {
    if (waiting) return
    waiting = true
    requestAnimationFrame(tick)
  }
  new MutationObserver(ask).observe(document.body, { subtree: true, childList: true, characterData: true, attributes: true })
  new ResizeObserver(ask).observe(document.documentElement)
  for (const event of ['scroll', 'input', 'change', 'pointerdown', 'pointerup', 'pointercancel', 'pointerover', 'pointerout', 'keydown', 'keyup', 'transitionend', 'animationend', 'resize', 'focusin', 'focusout']) {
    globalThis.addEventListener(event, ask, { capture: true, passive: true })
  }
  // The card can take the scene away (a new driver, a wake from sleep): the drawn machine comes back until it returns.
  canvas.addEventListener('webglcontextlost', (e) => {
    e.preventDefault()
    lost = true
    clearTimeout(resting)
    // Its place behind the page is said in the sheet that goes with it.
    canvas.style.display = 'none'
    style.remove()
    root.style.background = ''
    document.documentElement.classList.remove('is-real')
  })
  canvas.addEventListener('webglcontextrestored', () => globalThis.location.reload())
  void document.fonts.ready.then(ask)
  setInterval(() => { if (!moving) ask() }, 700)
  ask()
}

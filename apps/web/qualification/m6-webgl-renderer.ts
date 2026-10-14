/** Isolated shared canonical WebGL2 prototype. Preview and encoder use this same class. */
export interface GpuAdjustments {
  brightness: number;
  contrast: number;
  saturation: number;
  radius: number;
}
export const gpuNeutral: GpuAdjustments = {
  brightness: 0,
  contrast: 0,
  saturation: 100,
  radius: 0,
};
export const gpuColor: GpuAdjustments = { brightness: 4, contrast: 10, saturation: 120, radius: 0 };
export const gpuBlur: GpuAdjustments = { ...gpuColor, radius: 24 };
export function gpuLedger(width: number, height: number) {
  if (
    !Number.isSafeInteger(width) ||
    !Number.isSafeInteger(height) ||
    width < 1 ||
    height < 1 ||
    width * height > 2073600 ||
    Math.max(width, height) > 1920
  )
    throw new Error('Unsupported canonical effects geometry.');
  const pixels = width * height;
  // Two FP32 padded ping-pong textures; saved endpoint, default framebuffer and shared geometry Canvas.
  const scratchBytes = (width + 24) * (height + 24) * 16 * 2 + pixels * 4 * 3;
  if (scratchBytes > 96 * 1024 ** 2) throw new Error('Effects scratch exceeds 96 MiB.');
  return { scratchBytes, uploadedInputBytes: pixels * 4, referenceReadbackBytes: pixels * 8 };
}
const vertex = `#version 300 es
void main(){vec2 p=vec2(float((gl_VertexID<<1)&2),float(gl_VertexID&2));gl_Position=vec4(p*2.0-1.0,0.0,1.0);}`;
const header = `#version 300 es
precision highp float;
precision highp int;
uniform sampler2D source;
uniform sampler2D saved;
uniform ivec2 size;
uniform ivec2 shift;
uniform ivec2 direction;
uniform int before;
uniform int after;
uniform float brightness;
uniform float contrast;
uniform float saturation;
uniform float opacity;
uniform float firstOpacity;
uniform float weight;
out vec4 result;
vec4 pixel(ivec2 p){if(any(lessThan(p,ivec2(0)))||any(greaterThanEqual(p,size)))return vec4(0.0);return texelFetch(source,p,0);}
vec3 quantize(vec3 c){return floor(clamp(c,0.0,1.0)*255.0+0.5)/255.0;}
vec4 endpoint(vec4 p){return vec4(p.a>0.0?quantize(p.rgb/p.a):vec3(0.0),floor(clamp(p.a,0.0,1.0)*255.0+0.5)/255.0);}
`;
const fragments = {
  color: `${header}
void main(){vec4 p=pixel(ivec2(gl_FragCoord.xy));vec3 c=quantize(p.rgb+brightness/100.0);
c=quantize((c-0.5)*(1.0+contrast/100.0)+0.5);
float l=dot(c,vec3(0.2126,0.7152,0.0722));c=quantize(vec3(l)+(c-vec3(l))*saturation/100.0);
result=vec4(c*p.a,p.a);}`,
  box: `${header}
void main(){ivec2 p=ivec2(gl_FragCoord.xy)+shift;vec4 sum=vec4(0.0);
for(int k=-12;k<=12;k++){if(k>=-before&&k<=after)sum+=pixel(p+direction*k);}
result=sum/float(before+after+1);}`,
  save: `${header}
void main(){result=endpoint(pixel(ivec2(gl_FragCoord.xy)));}`,
  present: `${header}
void main(){ivec2 p=ivec2(gl_FragCoord.xy);p.y=size.y-1-p.y;vec4 c=endpoint(pixel(p));
c.a*=opacity;result=vec4(c.rgb*c.a,c.a);}`,
  pair: `${header}
void main(){ivec2 p=ivec2(gl_FragCoord.xy);p.y=size.y-1-p.y;
vec4 a=texelFetch(saved,p,0);vec4 b=endpoint(pixel(p));a.a*=firstOpacity;b.a*=opacity;
result=mix(vec4(a.rgb*a.a,a.a),vec4(b.rgb*b.a,b.a),weight);}`,
};
type ProgramKind = keyof typeof fragments;
type Target = {
  texture: WebGLTexture;
  framebuffer: WebGLFramebuffer;
  width: number;
  height: number;
};

export class CanonicalWebGL {
  readonly canvas: OffscreenCanvas;
  readonly ledger: ReturnType<typeof gpuLedger>;
  readonly capabilities: {
    renderer: string;
    vendor: string;
    version: string;
    float: boolean;
    maxTextureSize: number;
  };
  readonly stats = {
    texturesOpened: 0,
    texturesClosed: 0,
    framebuffersOpened: 0,
    framebuffersClosed: 0,
    programsOpened: 0,
    programsClosed: 0,
    shadersOpened: 0,
    shadersClosed: 0,
    syncsOpened: 0,
    syncsClosed: 0,
    contextLost: false,
    disposed: false,
  };
  private gl: WebGL2RenderingContext;
  private textures = new Set<WebGLTexture>();
  private framebuffers = new Set<WebGLFramebuffer>();
  private programs = new Map<ProgramKind, WebGLProgram>();
  private shaders = new Set<WebGLShader>();
  private syncs = new Set<WebGLSync>();
  private input!: WebGLTexture;
  private ping!: Target;
  private pong!: Target;
  private saved!: Target;
  private current!: Target;
  private onLost = (event: Event) => {
    event.preventDefault();
    this.stats.contextLost = true;
  };
  constructor(
    readonly width: number,
    readonly height: number,
  ) {
    this.ledger = gpuLedger(width, height);
    this.canvas = new OffscreenCanvas(width, height);
    const gl = this.canvas.getContext('webgl2', {
      alpha: true,
      premultipliedAlpha: true,
      antialias: false,
      depth: false,
      stencil: false,
      preserveDrawingBuffer: true,
    });
    if (!gl) throw new Error('Worker WebGL2 unavailable.');
    this.gl = gl;
    this.canvas.addEventListener('webglcontextlost', this.onLost);
    const debug = gl.getExtension('WEBGL_debug_renderer_info');
    const extension = gl.getExtension('EXT_color_buffer_float');
    this.capabilities = {
      renderer: String(gl.getParameter(debug?.UNMASKED_RENDERER_WEBGL ?? gl.RENDERER)),
      vendor: String(gl.getParameter(debug?.UNMASKED_VENDOR_WEBGL ?? gl.VENDOR)),
      version: String(gl.getParameter(gl.VERSION)),
      float: !!extension,
      maxTextureSize: Number(gl.getParameter(gl.MAX_TEXTURE_SIZE)),
    };
    try {
      if (!extension) throw new Error('EXT_color_buffer_float unavailable.');
      if (Math.max(width, height) + 24 > this.capabilities.maxTextureSize)
        throw new Error('Canonical halo exceeds GPU texture limit.');
      const vs = this.compile(gl.VERTEX_SHADER, vertex);
      for (const kind of Object.keys(fragments) as ProgramKind[]) {
        const fs = this.compile(gl.FRAGMENT_SHADER, fragments[kind]);
        const program = gl.createProgram();
        if (!program) throw new Error('Cannot allocate GPU program.');
        this.programs.set(kind, program);
        this.stats.programsOpened++;
        gl.attachShader(program, vs);
        gl.attachShader(program, fs);
        gl.linkProgram(program);
        if (!gl.getProgramParameter(program, gl.LINK_STATUS))
          throw new Error(`Shader link ${kind}: ${gl.getProgramInfoLog(program)}`);
        gl.detachShader(program, vs);
        gl.detachShader(program, fs);
        gl.deleteShader(fs);
        this.shaders.delete(fs);
        this.stats.shadersClosed++;
      }
      gl.deleteShader(vs);
      this.shaders.delete(vs);
      this.stats.shadersClosed++;
      this.input = this.texture(width, height, gl.RGBA8);
      this.ping = this.target(width + 24, height + 24, gl.RGBA32F);
      this.pong = this.target(width + 24, height + 24, gl.RGBA32F);
      this.saved = this.target(width, height, gl.RGBA8);
      gl.disable(gl.DITHER);
      gl.pixelStorei(gl.UNPACK_ALIGNMENT, 1);
      gl.pixelStorei(gl.UNPACK_PREMULTIPLY_ALPHA_WEBGL, false);
      gl.pixelStorei(gl.UNPACK_COLORSPACE_CONVERSION_WEBGL, gl.NONE);
      this.check();
    } catch (error) {
      this.dispose();
      throw error;
    }
  }
  private compile(kind: number, source: string) {
    const gl = this.gl,
      shader = gl.createShader(kind);
    if (!shader) throw new Error('Cannot allocate shader.');
    this.shaders.add(shader);
    this.stats.shadersOpened++;
    gl.shaderSource(shader, source);
    gl.compileShader(shader);
    if (!gl.getShaderParameter(shader, gl.COMPILE_STATUS))
      throw new Error(`Shader compile: ${gl.getShaderInfoLog(shader)}`);
    return shader;
  }
  private texture(width: number, height: number, format: number) {
    const gl = this.gl,
      texture = gl.createTexture();
    if (!texture) throw new Error('Cannot allocate texture.');
    this.textures.add(texture);
    this.stats.texturesOpened++;
    gl.bindTexture(gl.TEXTURE_2D, texture);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.NEAREST);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.NEAREST);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
    gl.texStorage2D(gl.TEXTURE_2D, 1, format, width, height);
    return texture;
  }
  private target(width: number, height: number, format: number): Target {
    const gl = this.gl,
      texture = this.texture(width, height, format),
      framebuffer = gl.createFramebuffer();
    if (!framebuffer) throw new Error('Cannot allocate framebuffer.');
    this.framebuffers.add(framebuffer);
    this.stats.framebuffersOpened++;
    gl.bindFramebuffer(gl.FRAMEBUFFER, framebuffer);
    gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, texture, 0);
    if (gl.checkFramebufferStatus(gl.FRAMEBUFFER) !== gl.FRAMEBUFFER_COMPLETE)
      throw new Error('GPU framebuffer incomplete.');
    return { texture, framebuffer, width, height };
  }
  private check() {
    if (this.stats.disposed || this.gl.isContextLost() || this.stats.contextLost)
      throw new Error('Effects WebGL context lost or disposed.');
    const error = this.gl.getError();
    if (error !== this.gl.NO_ERROR) throw new Error(`Effects WebGL error ${error}.`);
  }
  begin(background: [number, number, number, number]) {
    this.check();
    const gl = this.gl;
    gl.bindFramebuffer(gl.FRAMEBUFFER, null);
    gl.viewport(0, 0, this.width, this.height);
    gl.disable(gl.BLEND);
    gl.clearColor(...background);
    gl.clear(gl.COLOR_BUFFER_BIT);
  }
  upload(source: OffscreenCanvas | Uint8Array) {
    this.check();
    const gl = this.gl;
    gl.activeTexture(gl.TEXTURE0);
    gl.bindTexture(gl.TEXTURE_2D, this.input);
    if (source instanceof Uint8Array) {
      if (source.length !== this.width * this.height * 4)
        throw new Error('Invalid canonical input raster.');
      gl.texSubImage2D(
        gl.TEXTURE_2D,
        0,
        0,
        0,
        this.width,
        this.height,
        gl.RGBA,
        gl.UNSIGNED_BYTE,
        source,
      );
    } else {
      if (source.width !== this.width || source.height !== this.height)
        throw new Error('Non-canonical input canvas.');
      gl.texSubImage2D(gl.TEXTURE_2D, 0, 0, 0, gl.RGBA, gl.UNSIGNED_BYTE, source);
    }
  }
  private draw(
    kind: ProgramKind,
    texture: WebGLTexture,
    target: Target | null,
    width: number,
    height: number,
    size: [number, number],
    values: Record<string, number | [number, number]> = {},
  ) {
    const gl = this.gl,
      program = this.programs.get(kind)!;
    gl.bindFramebuffer(gl.FRAMEBUFFER, target?.framebuffer ?? null);
    gl.viewport(0, 0, width, height);
    gl.useProgram(program);
    gl.activeTexture(gl.TEXTURE0);
    gl.bindTexture(gl.TEXTURE_2D, texture);
    gl.uniform1i(gl.getUniformLocation(program, 'source'), 0);
    gl.uniform2i(gl.getUniformLocation(program, 'size'), ...size);
    gl.activeTexture(gl.TEXTURE1);
    gl.bindTexture(gl.TEXTURE_2D, this.saved.texture);
    gl.uniform1i(gl.getUniformLocation(program, 'saved'), 1);
    for (const [name, value] of Object.entries(values)) {
      const location = gl.getUniformLocation(program, name);
      if (Array.isArray(value)) gl.uniform2i(location, ...value);
      else if (name === 'before' || name === 'after') gl.uniform1i(location, value);
      else gl.uniform1f(location, value);
    }
    gl.drawArrays(gl.TRIANGLES, 0, 3);
  }
  process(settings: GpuAdjustments) {
    const { brightness, contrast, saturation, radius } = settings;
    if (
      ![brightness, contrast, saturation, radius].every(Number.isInteger) ||
      brightness < -100 ||
      brightness > 100 ||
      contrast < -100 ||
      contrast > 100 ||
      saturation < 0 ||
      saturation > 200 ||
      radius < 0 ||
      radius > 24
    )
      throw new Error('Invalid prototype effect settings.');
    const gl = this.gl,
      w = this.width,
      h = this.height;
    gl.disable(gl.BLEND);
    this.draw('color', this.input, this.ping, w, h, [w, h], { brightness, contrast, saturation });
    this.current = this.ping;
    if (!radius) return;
    const before = Math.floor(radius / 2),
      after = radius - before;
    this.draw('box', this.ping.texture, this.pong, w + radius, h, [w, h], {
      shift: [-after, 0],
      direction: [1, 0],
      before,
      after,
    });
    this.draw('box', this.pong.texture, this.ping, w, h, [w + radius, h], {
      shift: [after, 0],
      direction: [1, 0],
      before: after,
      after: before,
    });
    this.draw('box', this.ping.texture, this.pong, w, h + radius, [w, h], {
      shift: [0, -after],
      direction: [0, 1],
      before,
      after,
    });
    this.draw('box', this.pong.texture, this.ping, w, h, [w, h + radius], {
      shift: [0, after],
      direction: [0, 1],
      before: after,
      after: before,
    });
  }
  saveEndpoint() {
    this.gl.disable(this.gl.BLEND);
    this.draw('save', this.current.texture, this.saved, this.width, this.height, [
      this.width,
      this.height,
    ]);
  }
  present(opacity = 1) {
    if (opacity < 0 || opacity > 1) throw new Error('Invalid opacity.');
    const gl = this.gl;
    gl.enable(gl.BLEND);
    gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
    this.draw(
      'present',
      this.current.texture,
      null,
      this.width,
      this.height,
      [this.width, this.height],
      { opacity },
    );
  }
  presentPair(progress: number, kind: 'crossfade' | 'dissolve', firstOpacity = 1, opacity = 1) {
    if (progress < 0 || progress > 1) throw new Error('Invalid exact-time blend progress.');
    const weight = kind === 'dissolve' ? progress * progress * (3 - 2 * progress) : progress;
    const gl = this.gl;
    gl.enable(gl.BLEND);
    gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
    this.draw(
      'pair',
      this.current.texture,
      null,
      this.width,
      this.height,
      [this.width, this.height],
      { weight, firstOpacity, opacity },
    );
  }
  async finish(current: () => boolean = () => true) {
    this.check();
    const gl = this.gl,
      sync = gl.fenceSync(gl.SYNC_GPU_COMMANDS_COMPLETE, 0);
    if (!sync) throw new Error('GPU fence unavailable.');
    this.syncs.add(sync);
    this.stats.syncsOpened++;
    gl.flush();
    const started = performance.now();
    try {
      while (true) {
        if (!current()) throw new Error('GPU composition cancelled.');
        this.check();
        const status = gl.clientWaitSync(sync, 0, 0);
        if (status === gl.ALREADY_SIGNALED || status === gl.CONDITION_SATISFIED) return;
        if (status === gl.WAIT_FAILED || performance.now() - started > 15000)
          throw new Error('GPU completion failed or timed out.');
        await new Promise<void>((resolve) => setTimeout(resolve, 0));
      }
    } finally {
      gl.deleteSync(sync);
      this.syncs.delete(sync);
      this.stats.syncsClosed++;
    }
  }
  async bitmap(width = this.width, height = this.height) {
    this.check();
    return createImageBitmap(this.canvas, { resizeWidth: width, resizeHeight: height });
  }
  readPixels() {
    this.check();
    const gl = this.gl,
      bottom = new Uint8Array(this.width * this.height * 4),
      top = new Uint8Array(bottom.length);
    gl.bindFramebuffer(gl.FRAMEBUFFER, null);
    gl.readPixels(0, 0, this.width, this.height, gl.RGBA, gl.UNSIGNED_BYTE, bottom);
    const stride = this.width * 4;
    for (let y = 0; y < this.height; y++)
      top.set(
        bottom.subarray((this.height - 1 - y) * stride, (this.height - y) * stride),
        y * stride,
      );
    this.check();
    return top;
  }
  loseContext() {
    this.gl.getExtension('WEBGL_lose_context')?.loseContext();
  }
  dispose() {
    if (this.stats.disposed) return;
    const gl = this.gl;
    for (const sync of this.syncs) {
      gl.deleteSync(sync);
      this.stats.syncsClosed++;
    }
    this.syncs.clear();
    for (const shader of this.shaders) {
      gl.deleteShader(shader);
      this.stats.shadersClosed++;
    }
    this.shaders.clear();
    for (const program of this.programs.values()) {
      gl.deleteProgram(program);
      this.stats.programsClosed++;
    }
    this.programs.clear();
    for (const framebuffer of this.framebuffers) {
      gl.deleteFramebuffer(framebuffer);
      this.stats.framebuffersClosed++;
    }
    this.framebuffers.clear();
    for (const texture of this.textures) {
      gl.deleteTexture(texture);
      this.stats.texturesClosed++;
    }
    this.textures.clear();
    this.canvas.removeEventListener('webglcontextlost', this.onLost);
    this.canvas.width = 1;
    this.canvas.height = 1;
    gl.getExtension('WEBGL_lose_context')?.loseContext();
    this.stats.disposed = true;
  }
}

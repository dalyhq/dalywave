(() => {
  // ../../../DalyWave/apps/ui/app/lib/wave/shader.ts
  var VERT = "attribute vec2 aPos;void main(){gl_Position=vec4(aPos,0.0,1.0);}";
  var FRAG = `
precision highp float;
uniform vec2 uRes;
uniform float uTime;
uniform float uBeat;
uniform float uEnergy;
uniform vec3 uBands;
uniform float uExpand;
uniform float uFlash;
uniform vec3 uRipple;
uniform vec3 uC0;
uniform vec3 uC1;
uniform vec3 uC2;
uniform vec3 uC3;
uniform vec3 uS0;
uniform vec3 uS1;
uniform vec3 uS2;
uniform vec3 uS3;
uniform float uSpectrum;
uniform vec4 uLayout;
uniform vec2 uFade;
uniform float uFreq;
uniform vec4 uBox;
uniform float uBoxR;
// 1 — светлая тема: цвета C1..C3 и спектр — поглощение краски, uC0 — бумага
uniform float uLight;

float hash(vec2 p) {
  vec3 p3 = fract(vec3(p.xyx) * 0.1031);
  p3 += dot(p3, p3.yzx + 33.33);
  return fract((p3.x + p3.y) * p3.z);
}
float noise(vec2 p) {
  vec2 i = floor(p);
  vec2 f = fract(p);
  vec2 u = f * f * (3.0 - 2.0 * f);
  float a = hash(i);
  float b = hash(i + vec2(1.0, 0.0));
  float c = hash(i + vec2(0.0, 1.0));
  float d = hash(i + vec2(1.0, 1.0));
  return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}
float fbm(vec2 p) {
  float v = 0.0;
  float a = 0.5;
  for (int i = 0; i < 4; i++) {
    v += a * noise(p);
    p = mat2(1.6, 1.2, -1.2, 1.6) * p + 7.3;
    a *= 0.5;
  }
  return v;
}
float sdRoundBox(vec2 p, vec2 b, float r) {
  vec2 q = abs(p) - b + r;
  return length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - r;
}
// Блики в толще: тонкие линии там, где два искривлённых поля проходят через ноль
float caustic(vec2 p, float t) {
  vec2 a = p * vec2(9.0, 5.0);
  float f = sin(a.x + 1.7 * sin(a.y * 0.8 + t) + t * 0.6) + sin(a.y * 1.3 + 1.9 * sin(a.x * 0.7 - t * 0.8) - t * 0.4);
  float lines = 1.0 - smoothstep(0.0, 0.32, abs(f));
  return lines * lines;
}
// Спектр «Сумерек»: фиолетовый → пурпурный → розовый → оранжевый
vec3 spectrum(float k) {
  k = clamp(k, 0.0, 1.0);
  vec3 c = mix(uS0, uS1, smoothstep(0.0, 0.4, k));
  c = mix(c, uS2, smoothstep(0.4, 0.74, k));
  return mix(c, uS3, smoothstep(0.74, 1.0, k));
}
float ribbon(float x, float t, float amp) {
  return amp * (sin(x * 1.15 * uFreq + t * 0.35) + 0.55 * sin(x * 2.4 * uFreq - t * 0.42 + 3.6));
}

void main() {
  vec2 frag = gl_FragCoord.xy;
  vec2 p = (frag - 0.5 * uRes) / uRes.y;
  float ex = uExpand;
  float e = uEnergy;
  float t = uTime;

  float cs = cos(uLayout.x);
  float sn = sin(uLayout.x);
  vec2 q = vec2(cs * p.x + sn * p.y, -sn * p.x + cs * p.y);
  q.y -= uLayout.y;

  vec2 w = vec2(fbm(q * 1.3 + vec2(0.0, t * 0.1)), fbm(q * 1.3 + vec2(4.7, -t * 0.08)));
  q += (w - 0.5) * (0.07 + 0.12 * e + 0.06 * uBands.y) * (0.35 + 0.65 * ex);

  // Цвета ленты: при «любом настроении» меняются вдоль неё
  vec3 C1 = uC1;
  vec3 C2 = uC2;
  vec3 C3 = uC3;
  if (uSpectrum > 0.001) {
    float kx = frag.x / uRes.x * 0.92 + 0.04 + 0.06 * sin(t * 0.12 + q.y * 2.0);
    vec3 sp = spectrum(kx);
    C1 = mix(C1, sp * 0.32, uSpectrum);
    C2 = mix(C2, sp, uSpectrum);
    // Гребень: в темноте — почти белый свет, на бумаге — самая густая краска
    C3 = mix(C3, uLight > 0.5 ? sp * 1.35 : mix(sp, vec3(1.0, 0.94, 0.97), 0.62), uSpectrum);
  }

  float rd = abs(q.x - uRipple.x);
  float front = uRipple.y * 0.95;
  float ripEnv = exp(-abs(rd - front) * 4.5) * exp(-uRipple.y * 1.25) * uRipple.z;
  float rip = sin((rd - front) * 24.0) * ripEnv * 0.045;

  float amp = (0.055 + 0.1 * e) * uLayout.w * mix(0.1, 1.0, ex);
  float thick = (0.085 + 0.05 * e + 0.035 * uBands.x) * (1.0 + 0.18 * uBeat) * mix(0.12, 1.0, ex);

  float y0 = ribbon(q.x, t, amp) + rip;
  float dy = q.y - y0;
  float above = max(dy, 0.0);
  float below = max(-dy, 0.0);

  float tw = q.x * 1.7 * uFreq + t * 0.33 + 1.2 * sin(q.x * 0.7 * uFreq - t * 0.15);
  float faceH = thick * (1.5 + 1.2 * (0.5 + 0.5 * sin(tw)));
  float fz = below / faceH;
  float body = exp(-pow(fz, 1.5)) * exp(-above * above / (0.00035 + 0.0005 * e));

  float m = fbm(vec2(q.x * 1.9 * uFreq - t * 0.2, fz * 2.6 + t * 0.05));
  float ca = caustic(vec2(q.x * 0.42 * uFreq - t * 0.02, fz * 0.32 + 0.13), t * 0.45 + e);
  vec3 faceCol = mix(C1, C2, smoothstep(0.15, 0.9, m) * (1.0 - 0.55 * min(fz, 1.0)));

  // В темноте свет копится поверх основы; на светлом копится поглощение поверх чистой бумаги
  vec3 base = uLight > 0.5 ? vec3(0.0) : uC0;
  vec3 col = base;
  col += faceCol * body * (0.7 + 0.35 * uBeat + 0.15 * uBands.x);
  col += mix(C2, C3, 0.6) * ca * body * smoothstep(0.05, 0.4, fz) * (0.18 + 0.22 * e + 0.15 * uBeat);

  float sheen = 0.55 + 0.45 * sin(q.x * 3.1 * uFreq + t * 0.8 + 1.5 * sin(t * 0.3));
  float core = exp(-abs(dy) / (0.0042 + 0.005 * e + 0.004 * uBeat));
  col += C3 * core * (0.3 + 0.5 * sheen + 0.5 * uBeat + 0.2 * uBands.z) * ex;
  float glow = exp(-abs(dy) * (15.0 - 4.0 * e - 3.0 * uBeat));
  col += mix(C2, C3, 0.35) * glow * (0.1 + 0.12 * e + 0.2 * uBeat) * ex;

  for (int i = 1; i < 3; i++) {
    float fi = float(i);
    float yi = ribbon(q.x * (1.0 + 0.09 * fi), t - 0.7 * fi, amp * (0.8 - 0.15 * fi)) - (0.075 + 0.02 * e) * fi * ex + rip * 0.5;
    float di = q.y - yi;
    col += mix(C2, C3, 0.3) * exp(-abs(di) / (0.0035 + 0.0025 * fi)) * (0.2 / fi) * ex * body;
    col += C2 * exp(-abs(di) * 16.0) * (0.06 / fi) * ex;
  }

  float patch = smoothstep(0.3, 0.75, noise(vec2(q.x * 1.6 * uFreq - t * 0.12, 3.0)));
  float rn = noise(vec2(q.x * 26.0 * uFreq + w.x * 3.0, t * 0.3));
  float rays = smoothstep(0.45, 1.0, rn) * patch;
  float rayMask = smoothstep(0.0, 0.025, above) * exp(-above * (15.0 - 5.0 * e - 3.0 * uBeat));
  col += mix(C2, C3, 0.3) * rays * rayMask * (0.16 + 0.3 * e + 0.3 * uBeat) * ex;
  col += C1 * exp(-above * 5.0) * 0.1 * ex;

  col += C3 * ripEnv * 0.45 * exp(-abs(dy) * 8.0);

  if (uBox.z > 0.0) {
    float sd = sdRoundBox(p - uBox.xy, uBox.zw, uBoxR);
    float halo = exp(-max(sd, 0.0) * 13.0) * (0.5 + 0.5 * uBeat);
    col += mix(C2, C3, 0.3) * halo * (0.25 + 0.75 * min(body + glow, 1.0)) * 0.8;
    col += C1 * exp(-max(sd, 0.0) * 4.0) * 0.35;
  }

  float fx = frag.x / uRes.x;
  float fade = 1.0;
  if (uFade.x > 0.0) fade *= mix(0.4, 1.0, smoothstep(0.0, uFade.x, fx));
  if (uFade.y > 0.0) fade *= mix(0.6, 1.0, smoothstep(1.0, 1.0 - uFade.y, fx));
  col = base + (col - base) * fade;

  col += C3 * uFlash * (0.35 * min(body + core, 1.4) + 0.05 + 0.15 * glow);

  vec2 vp = frag / uRes - 0.5;
  col *= 1.0 - 0.6 * dot(vp, vp);

  col = uLight > 0.5 ? uC0 * exp(-col) : 1.0 - exp(-col * 1.45);
  col = pow(max(col, 0.0), vec3(1.0 / 2.2));
  col += (hash(frag + fract(t * 7.0) * 61.0) - 0.5) / 180.0;
  gl_FragColor = vec4(col, 1.0);
}`;

  // ../../../DalyWave/apps/ui/app/lib/wave/engine.ts
  var WAVE_MOODS = {
    any: { pal: ["#07050f", "#1d1048", "#b01cf0", "#ffd8ea"], energy: 0.5, spectrum: 1 },
    energetic: { pal: ["#0e0602", "#7a2208", "#ff6a1a", "#ffd27a"], energy: 0.78, spectrum: 0 },
    happy: { pal: ["#0c0410", "#5c0f5e", "#ff4fa8", "#ffe9a8"], energy: 0.66, spectrum: 0 },
    calm: { pal: ["#020509", "#0a2a52", "#1d8cbc", "#aef0ff"], energy: 0.42, spectrum: 0 },
    sad: { pal: ["#05040b", "#1c1946", "#5b50c4", "#d3ccff"], energy: 0.3, spectrum: 0 }
  };
  var SPECTRUM = ["#4b21ff", "#b01cf0", "#ff3d7a", "#ff9a3c"];
  var WAVE_MOODS_LIGHT = {
    any: ["#fbfafc", "#e6d6f4", "#b01cf0", "#5a14b8"],
    energetic: ["#fffaf6", "#ffd8b8", "#ff7a2a", "#b83c0a"],
    happy: ["#fff8fb", "#ffd3ea", "#ff4fa8", "#a8166a"],
    calm: ["#f6fafd", "#cfe8f5", "#2a9ccc", "#0a5486"],
    sad: ["#f9f8ff", "#dcd8fb", "#7a6ee0", "#372c94"]
  };
  var LAYOUTS = {
    hero: { tilt: 0.09, offset: -0.06, fadeL: 0.42, fadeR: 0, amp: 1, freq: 1 },
    "hero-phone": { tilt: -0.42, offset: 0.1, fadeL: 0, fadeR: 0, amp: 1, freq: 2.2 },
    stage: { tilt: -0.06, offset: 0, fadeL: 0, fadeR: 0, amp: 0.85, freq: 1 },
    "stage-phone": { tilt: -0.18, offset: 0, fadeL: 0, fadeR: 0, amp: 0.9, freq: 2 },
    full: { tilt: -0.12, offset: 0.02, fadeL: 0, fadeR: 0, amp: 1.25, freq: 1 },
    "full-phone": { tilt: -0.5, offset: 0.06, fadeL: 0, fadeR: 0, amp: 1.1, freq: 2 },
    card: { tilt: -0.2, offset: 0, fadeL: 0, fadeR: 0, amp: 0.9, freq: 1.6 }
  };
  var clamp = (v, a, b) => Math.min(b, Math.max(a, v));
  var lerp = (a, b, k) => a + (b - a) * k;
  var easeInOut = (k) => k < 0.5 ? 4 * k * k * k : 1 - Math.pow(-2 * k + 2, 3) / 2;
  var easeOutExpo = (k) => k >= 1 ? 1 : 1 - Math.pow(2, -10 * k);
  function hexToLin(hex) {
    const n = parseInt(hex.replace("#", ""), 16);
    return [n >> 16 & 255, n >> 8 & 255, n & 255].map((c) => Math.pow(c / 255, 2.2));
  }
  var mixLin = (a, b, k) => [lerp(a[0], b[0], k), lerp(a[1], b[1], k), lerp(a[2], b[2], k)];
  var absorb = (c) => c.map((v) => Math.min(4, -Math.log(Math.max(v, 0.018))));
  function buildPalette(mood, cover, light = false) {
    const spec = WAVE_MOODS[mood];
    const base = (light ? WAVE_MOODS_LIGHT[mood] : spec.pal).map(hexToLin);
    let c = base;
    if (cover?.length && spec.spectrum === 0) {
      const vivid = hexToLin(cover[0]);
      const deep = hexToLin(cover[1] ?? cover[0]);
      c = light ? [base[0], mixLin(base[1], vivid, 0.1), mixLin(base[2], vivid, 0.08), base[3]] : [mixLin(base[0], deep, 0.05), mixLin(base[1], deep, 0.12), mixLin(base[2], vivid, 0.08), base[3]];
    }
    return { c: light ? [c[0], absorb(c[1]), absorb(c[2]), absorb(c[3])] : c, spectrum: spec.spectrum };
  }
  function pulse(beatPos) {
    const phase = beatPos - Math.floor(beatPos);
    const accent = Math.floor(beatPos) % 4 === 0 ? 1 : 0.62;
    return Math.min(1, phase / 0.035) * Math.exp(-phase * 5.2) * accent;
  }
  var UNIFORMS = ["uRes", "uTime", "uBeat", "uEnergy", "uBands", "uExpand", "uFlash", "uRipple", "uC0", "uC1", "uC2", "uC3", "uS0", "uS1", "uS2", "uS3", "uSpectrum", "uLayout", "uFade", "uFreq", "uBox", "uBoxR", "uLight"];

  class WaveEngine {
    canvas;
    gl = null;
    u = {};
    container = null;
    boxEl = null;
    box = null;
    layout = LAYOUTS.hero;
    visible = false;
    lowPower = false;
    raf = 0;
    lastT = 0;
    lastDraw = 0;
    ro;
    io;
    reduced;
    listeners = new Set;
    tap = null;
    freq = null;
    prev = null;
    wave = null;
    fMean = 0;
    fDev = 0;
    lastOnset = 0;
    peak = 0.05;
    onset = 0;
    lastLevels = null;
    prevBands = [0, 0, 0];
    envFast = 0;
    envSlow = 0;
    spectrumLin = SPECTRUM.map(hexToLin);
    spectrumInk = this.spectrumLin.map(absorb);
    themeLight = false;
    forceDark = false;
    glError = null;
    pal = buildPalette("any", null, document.documentElement.dataset.theme === "light");
    palFrom = null;
    palTo = null;
    palT = 1;
    cover = null;
    manualEnergy = null;
    energyTarget = WAVE_MOODS.any.energy;
    beatOrigin = 0;
    expand = 1;
    expandFrom = 1;
    expandAt = -1;
    flash = 0;
    ripple = [0, 9, 0];
    time = 17.3;
    state = { mood: "any", energy: 0.3, beat: 0, pulse: 0, bands: [0, 0, 0], bpm: 120, playing: false, source: "idle", fps: 0 };
    constructor() {
      this.canvas = document.createElement("canvas");
      this.canvas.className = "wave-canvas";
      this.canvas.setAttribute("aria-hidden", "true");
      this.reduced = matchMedia("(prefers-reduced-motion: reduce)");
      this.beatOrigin = performance.now();
      const root = document.documentElement;
      this.themeLight = root.dataset.theme === "light";
      new MutationObserver(() => {
        const light = root.dataset.theme === "light";
        if (light === this.themeLight)
          return;
        this.themeLight = light;
        this.setMood(this.state.mood, { instant: true });
      }).observe(root, { attributes: true, attributeFilter: ["data-theme"] });
      this.initGL();
      this.ro = new ResizeObserver(() => this.resize());
      this.io = new IntersectionObserver((entries) => {
        this.visible = entries.some((e) => e.isIntersecting);
        this.kick();
      });
      document.addEventListener("visibilitychange", () => this.kick());
      this.reduced.addEventListener("change", () => this.kick());
      this.canvas.addEventListener("webglcontextlost", (e) => {
        e.preventDefault();
        cancelAnimationFrame(this.raf);
        this.raf = 0;
      });
      this.canvas.addEventListener("webglcontextrestored", () => {
        this.initGL();
        this.resize();
        this.kick();
      });
    }
    get supported() {
      return !!this.gl;
    }
    initGL() {
      const opts = { antialias: false, alpha: false, depth: false, stencil: false, premultipliedAlpha: false, powerPreference: "high-performance" };
      const gl = this.canvas.getContext("webgl2", opts) ?? this.canvas.getContext("webgl", opts);
      this.gl = gl;
      if (!gl)
        return;
      const compile = (type, src) => {
        const s = gl.createShader(type);
        if (!s)
          return null;
        gl.shaderSource(s, src);
        gl.compileShader(s);
        if (!gl.getShaderParameter(s, gl.COMPILE_STATUS)) {
          this.glError = gl.getShaderInfoLog(s);
          return null;
        }
        return s;
      };
      const vs = compile(gl.VERTEX_SHADER, VERT);
      const fs = compile(gl.FRAGMENT_SHADER, FRAG);
      const prog = gl.createProgram();
      if (!vs || !fs || !prog) {
        this.gl = null;
        return;
      }
      gl.attachShader(prog, vs);
      gl.attachShader(prog, fs);
      gl.bindAttribLocation(prog, 0, "aPos");
      gl.linkProgram(prog);
      if (!gl.getProgramParameter(prog, gl.LINK_STATUS)) {
        this.glError = gl.getProgramInfoLog(prog);
        this.gl = null;
        return;
      }
      gl.useProgram(prog);
      const buf = gl.createBuffer();
      gl.bindBuffer(gl.ARRAY_BUFFER, buf);
      gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 3, -1, -1, 3]), gl.STATIC_DRAW);
      gl.enableVertexAttribArray(0);
      gl.vertexAttribPointer(0, 2, gl.FLOAT, false, 0, 0);
      for (const name of UNIFORMS)
        this.u[name] = gl.getUniformLocation(prog, name);
    }
    mount(container, opts = {}) {
      this.layout = LAYOUTS[opts.layout ?? "hero"];
      this.boxEl = opts.box ?? null;
      const wasLight = this.light;
      this.forceDark = !!opts.dark;
      if (this.light !== wasLight)
        this.setMood(this.state.mood, { instant: true });
      if (this.container !== container) {
        if (this.container) {
          this.ro.unobserve(this.container);
          this.io.unobserve(this.container);
        }
        this.container = container;
        container.prepend(this.canvas);
        this.ro.observe(container);
        this.io.observe(container);
      }
      container.classList.toggle("wave-fallback", !this.gl);
      this.resize();
      this.kick();
    }
    unmount(container) {
      if (this.container !== container)
        return;
      this.ro.unobserve(container);
      this.io.unobserve(container);
      this.canvas.remove();
      this.container = null;
      this.visible = false;
      this.kick();
    }
    remeasure() {
      this.measureBox();
      if (this.isStatic())
        this.draw();
    }
    resize() {
      const c = this.container;
      if (!c)
        return;
      const w = Math.max(1, c.clientWidth);
      const h = Math.max(1, c.clientHeight);
      let scale = Math.min(window.devicePixelRatio || 1, 2);
      const budget = 2400000;
      if (w * h * scale * scale > budget)
        scale = Math.sqrt(budget / (w * h));
      const W = Math.round(w * scale);
      const H = Math.round(h * scale);
      const changed = this.canvas.width !== W || this.canvas.height !== H;
      if (changed) {
        this.canvas.width = W;
        this.canvas.height = H;
      }
      this.lowPower = w < 600;
      this.measureBox();
      if (changed || this.isStatic())
        this.draw();
    }
    measureBox() {
      this.box = null;
      if (!this.boxEl || !this.container)
        return;
      const r = this.boxEl.getBoundingClientRect();
      const c = this.container.getBoundingClientRect();
      if (!r.width || !c.height)
        return;
      const cx = (r.left + r.width / 2 - c.left - c.width / 2) / c.height;
      const cy = -(r.top + r.height / 2 - c.top - c.height / 2) / c.height;
      const radius = parseFloat(getComputedStyle(this.boxEl).borderTopLeftRadius) || 0;
      this.box = [cx, cy, r.width / 2 / c.height, r.height / 2 / c.height, radius / c.height];
    }
    get light() {
      return this.themeLight && !this.forceDark;
    }
    isStatic() {
      return this.reduced.matches;
    }
    active() {
      return !!(this.gl && this.container && this.visible && !document.hidden && !this.isStatic());
    }
    kick() {
      if (this.isStatic()) {
        cancelAnimationFrame(this.raf);
        this.raf = 0;
        this.state.beat = 0;
        this.state.pulse = 0;
        this.expand = 1;
        this.flash = 0;
        this.ripple = [0, 9, 0];
        if (this.palT < 1 && this.palTo) {
          this.pal = this.palTo;
          this.palT = 1;
        }
        this.draw();
        return;
      }
      if (this.active() && !this.raf) {
        this.lastT = performance.now();
        this.raf = requestAnimationFrame(this.frame);
      }
    }
    frame = (now) => {
      this.raf = 0;
      if (!this.active())
        return;
      this.raf = requestAnimationFrame(this.frame);
      if (this.lowPower && now - this.lastDraw < 31)
        return;
      const dt = Math.min(0.25, (now - this.lastT) / 1000);
      this.lastT = now;
      if (this.lastDraw)
        this.state.fps = lerp(this.state.fps || 30, 1000 / Math.max(1, now - this.lastDraw), 0.1);
      this.lastDraw = now;
      this.update(dt, now);
      this.draw();
      for (const fn of this.listeners)
        fn(this.state);
    };
    update(dt, now) {
      const s = this.state;
      if (this.palT < 1 && this.palFrom && this.palTo) {
        this.palT = Math.min(1, this.palT + dt / 1.2);
        const k = easeInOut(this.palT);
        const from = this.palFrom;
        const to = this.palTo;
        this.pal = {
          c: from.c.map((c, i) => mixLin(c, to.c[i], k)),
          spectrum: lerp(from.spectrum, to.spectrum, k)
        };
      }
      if (this.expandAt >= 0) {
        const k = clamp((now - this.expandAt) / 1600, 0, 1);
        this.expand = lerp(this.expandFrom, 1, easeOutExpo(k));
        if (k >= 1)
          this.expandAt = -1;
      }
      this.flash *= Math.exp(-dt * 2.6);
      this.ripple[1] += dt;
      if (this.tap && s.playing) {
        this.readAudio(dt, now);
        s.source = "audio";
      } else {
        s.source = s.playing ? "clock" : "idle";
        s.bands = s.bands.map((v) => v * Math.exp(-dt * 3));
        s.pulse *= Math.exp(-dt * 6);
        if (s.playing)
          s.beat = pulse((now - this.beatOrigin) / 1000 * (s.bpm / 60));
        else
          s.beat = 0.12 * (0.5 + 0.5 * Math.sin(now / 1000 * 0.9));
        const target = this.manualEnergy ?? (s.playing ? this.energyTarget : 0.16);
        s.energy = lerp(s.energy, target, 1 - Math.exp(-dt * 2.2));
      }
      this.time += dt * (0.16 + 0.62 * s.energy);
    }
    readAudio(dt, now) {
      const tap = this.tap;
      if (tap.analyser)
        this.readAnalyser(tap.analyser, dt, now);
      else
        this.readLevels(dt, now);
    }
    grid() {
      const tap = this.tap;
      if (!tap.bpm)
        return 0;
      const pos = (tap.time() - (tap.phase ?? 0)) * (tap.bpm / 60);
      this.state.bpm = tap.bpm;
      return pos >= 0 ? pulse(pos) : 0;
    }
    follow(rms, bass, dt) {
      const s = this.state;
      this.peak = Math.max(this.peak * Math.exp(-dt * 0.15), rms, 0.02);
      const target = clamp(Math.pow(rms / this.peak, 1.4) * 0.95 + bass * 0.25, 0, 1);
      s.energy = lerp(s.energy, this.manualEnergy ?? target, 1 - Math.exp(-dt * 4));
      this.followPulse(rms, dt);
    }
    followPulse(rms, dt) {
      const s = this.state;
      this.envFast = lerp(this.envFast, rms, 1 - Math.exp(-dt * (rms > this.envFast ? 40 : 10)));
      this.envSlow = lerp(this.envSlow, rms, 1 - Math.exp(-dt * 1.5));
      const loud = clamp(rms / this.peak, 0, 1);
      const audible = rms > 0.004 ? 1 : 0;
      const swell = clamp((this.envFast - this.envSlow) / (this.peak * 0.3), 0, 1);
      const target = audible * Math.max(swell, this.onset * 0.9 * loud, this.grid() * 0.6 * loud);
      s.pulse = lerp(s.pulse, target, 1 - Math.exp(-dt * (target > s.pulse ? 35 : 5)));
    }
    readLevels(dt, now) {
      const s = this.state;
      const l = this.tap.levels?.() ?? null;
      const norm = (x) => clamp((20 * Math.log10(Math.max(x, 0.000001)) + 66) / 60, 0, 1);
      const raw = l ? [norm(l.bands[0]), norm(l.bands[1]), norm(l.bands[2])] : [0, 0, 0];
      s.bands = s.bands.map((v, i) => lerp(v, raw[i], 1 - Math.exp(-dt * 14)));
      if (l && l !== this.lastLevels) {
        this.lastLevels = l;
        let flux = 0;
        for (let i = 0;i < 3; i++)
          flux += Math.max(0, raw[i] - this.prevBands[i]);
        flux /= 3;
        this.prevBands = raw;
        this.fMean = lerp(this.fMean, flux, 0.06);
        this.fDev = lerp(this.fDev, Math.abs(flux - this.fMean), 0.06);
        if (flux > this.fMean + 1.7 * this.fDev + 0.01 && now - this.lastOnset > 170) {
          this.lastOnset = now;
          this.onset = 1;
        }
      }
      this.onset *= Math.exp(-dt * 7);
      s.beat = Math.max(this.grid() * 0.8, this.onset * 0.95);
      this.follow(l?.rms ?? 0, raw[0], dt);
    }
    readAnalyser(an, dt, now) {
      const s = this.state;
      if (!this.freq || this.freq.length !== an.frequencyBinCount) {
        this.freq = new Uint8Array(an.frequencyBinCount);
        this.prev = new Uint8Array(an.frequencyBinCount);
        this.wave = new Float32Array(an.fftSize);
      }
      const freq = this.freq;
      const prev = this.prev;
      const wave = this.wave;
      an.getByteFrequencyData(freq);
      an.getFloatTimeDomainData(wave);
      const hz = an.context.sampleRate / an.fftSize;
      const band = (lo, hi) => {
        const a = Math.max(1, Math.floor(lo / hz));
        const b = Math.min(freq.length - 1, Math.ceil(hi / hz));
        let sum2 = 0;
        for (let i = a;i <= b; i++)
          sum2 += freq[i];
        return sum2 / ((b - a + 1) * 255);
      };
      const raw = [band(30, 150), band(150, 2000), band(2000, 9000)];
      s.bands = s.bands.map((v, i) => lerp(v, raw[i], 1 - Math.exp(-dt * 14)));
      let flux = 0;
      const lim = Math.min(freq.length, Math.ceil(7000 / hz));
      for (let i = 1;i < lim; i++) {
        const d = freq[i] - prev[i];
        if (d > 0)
          flux += d;
        prev[i] = freq[i];
      }
      flux /= lim * 255;
      this.fMean = lerp(this.fMean, flux, 0.06);
      this.fDev = lerp(this.fDev, Math.abs(flux - this.fMean), 0.06);
      if (flux > this.fMean + 1.7 * this.fDev + 0.004 && now - this.lastOnset > 170) {
        this.lastOnset = now;
        this.onset = 1;
      }
      this.onset *= Math.exp(-dt * 7);
      s.beat = Math.max(this.grid() * 0.8, this.onset * 0.95);
      let sum = 0;
      for (let i = 0;i < wave.length; i++)
        sum += wave[i] * wave[i];
      this.follow(Math.sqrt(sum / wave.length), raw[0], dt);
    }
    draw() {
      const gl = this.gl;
      if (!gl || !this.container)
        return;
      const s = this.state;
      const u = this.u;
      const L = this.layout;
      const still = this.isStatic();
      gl.viewport(0, 0, this.canvas.width, this.canvas.height);
      gl.uniform2f(u.uRes, this.canvas.width, this.canvas.height);
      gl.uniform1f(u.uTime, this.time);
      gl.uniform1f(u.uBeat, still ? 0 : s.beat);
      gl.uniform1f(u.uEnergy, still ? Math.max(s.energy, 0.42) : s.energy);
      gl.uniform3f(u.uBands, s.bands[0], s.bands[1], s.bands[2]);
      gl.uniform1f(u.uExpand, still ? 1 : this.expand);
      gl.uniform1f(u.uFlash, still ? 0 : this.flash);
      gl.uniform3f(u.uRipple, this.ripple[0], this.ripple[1], this.ripple[2]);
      const [c0, c1, c2, c3] = this.pal.c;
      gl.uniform3f(u.uC0, c0[0], c0[1], c0[2]);
      gl.uniform3f(u.uC1, c1[0], c1[1], c1[2]);
      gl.uniform3f(u.uC2, c2[0], c2[1], c2[2]);
      gl.uniform3f(u.uC3, c3[0], c3[1], c3[2]);
      const [s0, s1, s2, s3] = this.light ? this.spectrumInk : this.spectrumLin;
      gl.uniform3f(u.uS0, s0[0], s0[1], s0[2]);
      gl.uniform3f(u.uS1, s1[0], s1[1], s1[2]);
      gl.uniform3f(u.uS2, s2[0], s2[1], s2[2]);
      gl.uniform3f(u.uS3, s3[0], s3[1], s3[2]);
      gl.uniform1f(u.uSpectrum, this.pal.spectrum);
      gl.uniform4f(u.uLayout, L.tilt, L.offset, 0, L.amp);
      gl.uniform2f(u.uFade, L.fadeL, L.fadeR);
      gl.uniform1f(u.uFreq, L.freq);
      gl.uniform1f(u.uLight, this.light ? 1 : 0);
      if (this.box) {
        gl.uniform4f(u.uBox, this.box[0], this.box[1], this.box[2], this.box[3]);
        gl.uniform1f(u.uBoxR, this.box[4]);
      } else {
        gl.uniform4f(u.uBox, 0, 0, 0, 0);
        gl.uniform1f(u.uBoxR, 0);
      }
      gl.drawArrays(gl.TRIANGLES, 0, 3);
    }
    setMood(mood, opts = {}) {
      this.state.mood = mood;
      const next = buildPalette(mood, this.cover, this.light);
      if (opts.instant || this.isStatic()) {
        this.pal = next;
        this.palT = 1;
        this.draw();
      } else {
        this.palFrom = { c: this.pal.c.map((c) => [...c]), spectrum: this.pal.spectrum };
        this.palTo = next;
        this.palT = 0;
        this.kick();
      }
      if (this.manualEnergy == null)
        this.energyTarget = WAVE_MOODS[mood].energy;
    }
    setCover(colors, opts = {}) {
      this.cover = colors?.length ? colors : null;
      this.setMood(this.state.mood, opts);
    }
    setEnergy(v) {
      this.manualEnergy = v == null ? null : clamp(v, 0, 1);
      this.kick();
    }
    setTrackEnergy(v) {
      this.energyTarget = clamp(v, 0, 1);
    }
    setBpm(bpm) {
      const s = this.state;
      const now = performance.now();
      const pos = (now - this.beatOrigin) / 1000 * (s.bpm / 60);
      s.bpm = clamp(bpm || 120, 40, 220);
      this.beatOrigin = now - pos % 1 / (s.bpm / 60) * 1000;
    }
    setPlaying(on) {
      const s = this.state;
      if (on && !s.playing)
        this.beatOrigin = performance.now();
      s.playing = on;
      this.kick();
    }
    setAudioTap(tap) {
      this.tap = tap;
      this.envFast = 0;
      this.envSlow = 0;
      this.peak = 0.05;
      this.lastLevels = null;
    }
    start() {
      this.expandFrom = 0;
      this.expand = 0;
      this.expandAt = performance.now();
      this.flash = Math.max(this.flash, 0.55);
      this.setPlaying(true);
    }
    skip() {
      this.ripple = [(Math.random() - 0.5) * 0.6, 0, 1];
      this.state.energy *= 0.7;
      this.beatOrigin = performance.now();
      this.kick();
    }
    like() {
      this.flash = 1;
      this.kick();
    }
    onFrame(fn) {
      this.listeners.add(fn);
      return () => this.listeners.delete(fn);
    }
  }
  var engine = null;
  function getWaveEngine() {
    engine ??= new WaveEngine;
    return engine;
  }

  // entry.tmp.ts
  window.waveEngine = getWaveEngine;
})();

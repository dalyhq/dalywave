// Живая волна DalyWave: тот же рисунок, что на сайте (apps/ui/app/lib/wave/shader.ts) и на Mac (apps/apple/Shared/Resources/Wave.msl).
// Собирается на устройстве при первом показе
cbuffer Wave : register(b0) {
  float4 C0, C1, C2, C3;
  float4 S0, S1, S2, S3;
  // Наклон, сдвиг, размах, частота
  float4 Layout;
  float4 Bands;
  // Где волна пошла от нажатия, сколько прошло, сила
  float4 Ripple;
  float2 Res;
  float2 Fade;
  float Time, Beat, Energy, Expand;
  // 1 — светлая тема: цвета C1..C3 и спектр — поглощение краски, C0 — бумага
  float Flash, Spectrum, Light;
  // 1 — только свет, без фона: ложится поверх обложки
  float Additive;
};

float hash(float2 p) {
  float3 p3 = frac(float3(p.xyx) * 0.1031);
  p3 += dot(p3, p3.yzx + 33.33);
  return frac((p3.x + p3.y) * p3.z);
}
float noise(float2 p) {
  float2 i = floor(p);
  float2 f = frac(p);
  float2 u = f * f * (3.0 - 2.0 * f);
  float a = hash(i);
  float b = hash(i + float2(1.0, 0.0));
  float c = hash(i + float2(0.0, 1.0));
  float d = hash(i + float2(1.0, 1.0));
  return lerp(lerp(a, b, u.x), lerp(c, d, u.x), u.y);
}
float fbm(float2 p) {
  float v = 0.0;
  float a = 0.5;
  for (int i = 0; i < 4; i++) {
    v += a * noise(p);
    p = float2(1.6 * p.x - 1.2 * p.y, 1.2 * p.x + 1.6 * p.y) + 7.3;
    a *= 0.5;
  }
  return v;
}
// Блики в толще: тонкие линии там, где два искривлённых поля проходят через ноль
float caustic(float2 p, float t) {
  float2 a = p * float2(9.0, 5.0);
  float f = sin(a.x + 1.7 * sin(a.y * 0.8 + t) + t * 0.6) + sin(a.y * 1.3 + 1.9 * sin(a.x * 0.7 - t * 0.8) - t * 0.4);
  float lines = 1.0 - smoothstep(0.0, 0.32, abs(f));
  return lines * lines;
}
// Спектр «Сумерек»: фиолетовый → пурпурный → розовый → оранжевый
float3 spectrumAt(float k) {
  k = clamp(k, 0.0, 1.0);
  float3 c = lerp(S0.rgb, S1.rgb, smoothstep(0.0, 0.4, k));
  c = lerp(c, S2.rgb, smoothstep(0.4, 0.74, k));
  return lerp(c, S3.rgb, smoothstep(0.74, 1.0, k));
}
float ribbon(float x, float t, float amp) {
  return amp * (sin(x * 1.15 * Layout.w + t * 0.35) + 0.55 * sin(x * 2.4 * Layout.w - t * 0.42 + 3.6));
}

float4 main(float4 pos : SV_Position) : SV_Target {
  float2 frag = float2(pos.x, Res.y - pos.y);
  float2 p = (frag - 0.5 * Res) / Res.y;
  float ex = Expand;
  float e = Energy;
  float t = Time;

  float cs = cos(Layout.x);
  float sn = sin(Layout.x);
  float2 q = float2(cs * p.x + sn * p.y, -sn * p.x + cs * p.y);
  q.y -= Layout.y;

  float2 warp = float2(fbm(q * 1.3 + float2(0.0, t * 0.1)), fbm(q * 1.3 + float2(4.7, -t * 0.08)));
  q += (warp - 0.5) * (0.07 + 0.12 * e + 0.06 * Bands.y) * (0.35 + 0.65 * ex);

  // Цвета ленты: при «любом настроении» меняются вдоль неё
  float3 c1 = C1.rgb;
  float3 c2 = C2.rgb;
  float3 c3 = C3.rgb;
  if (Spectrum > 0.001) {
    float kx = frag.x / Res.x * 0.92 + 0.04 + 0.06 * sin(t * 0.12 + q.y * 2.0);
    float3 sp = spectrumAt(kx);
    c1 = lerp(c1, sp * 0.32, Spectrum);
    c2 = lerp(c2, sp, Spectrum);
    // Гребень: в темноте — почти белый свет, на бумаге — самая густая краска
    c3 = lerp(c3, Light > 0.5 ? sp * 1.35 : lerp(sp, float3(1.0, 0.94, 0.97), 0.62), Spectrum);
  }

  float rd = abs(q.x - Ripple.x);
  float front = Ripple.y * 0.95;
  float ripEnv = exp(-abs(rd - front) * 4.5) * exp(-Ripple.y * 1.25) * Ripple.z;
  float rip = sin((rd - front) * 24.0) * ripEnv * 0.045;

  float amp = (0.055 + 0.1 * e) * Layout.z * lerp(0.1, 1.0, ex);
  float thick = (0.085 + 0.05 * e + 0.035 * Bands.x) * (1.0 + 0.18 * Beat) * lerp(0.12, 1.0, ex);

  float y0 = ribbon(q.x, t, amp) + rip;
  float dy = q.y - y0;
  float above = max(dy, 0.0);
  float below = max(-dy, 0.0);

  float tw = q.x * 1.7 * Layout.w + t * 0.33 + 1.2 * sin(q.x * 0.7 * Layout.w - t * 0.15);
  float faceH = thick * (1.5 + 1.2 * (0.5 + 0.5 * sin(tw)));
  float fz = below / faceH;
  float body = exp(-pow(fz, 1.5)) * exp(-above * above / (0.00035 + 0.0005 * e));

  float m = fbm(float2(q.x * 1.9 * Layout.w - t * 0.2, fz * 2.6 + t * 0.05));
  float ca = caustic(float2(q.x * 0.42 * Layout.w - t * 0.02, fz * 0.32 + 0.13), t * 0.45 + e);
  float3 faceCol = lerp(c1, c2, smoothstep(0.15, 0.9, m) * (1.0 - 0.55 * min(fz, 1.0)));

  // В темноте свет копится поверх основы; на светлом копится поглощение поверх чистой бумаги
  float3 base = Light > 0.5 ? float3(0.0, 0.0, 0.0) : C0.rgb;
  float3 col = base;
  col += faceCol * body * (0.7 + 0.35 * Beat + 0.15 * Bands.x);
  col += lerp(c2, c3, 0.6) * ca * body * smoothstep(0.05, 0.4, fz) * (0.18 + 0.22 * e + 0.15 * Beat);

  float sheen = 0.55 + 0.45 * sin(q.x * 3.1 * Layout.w + t * 0.8 + 1.5 * sin(t * 0.3));
  float core = exp(-abs(dy) / (0.0042 + 0.005 * e + 0.004 * Beat));
  col += c3 * core * (0.3 + 0.5 * sheen + 0.5 * Beat + 0.2 * Bands.z) * ex;
  float glow = exp(-abs(dy) * (15.0 - 4.0 * e - 3.0 * Beat));
  col += lerp(c2, c3, 0.35) * glow * (0.1 + 0.12 * e + 0.2 * Beat) * ex;

  for (int i = 1; i < 3; i++) {
    float fi = float(i);
    float yi = ribbon(q.x * (1.0 + 0.09 * fi), t - 0.7 * fi, amp * (0.8 - 0.15 * fi)) - (0.075 + 0.02 * e) * fi * ex + rip * 0.5;
    float di = q.y - yi;
    col += lerp(c2, c3, 0.3) * exp(-abs(di) / (0.0035 + 0.0025 * fi)) * (0.2 / fi) * ex * body;
    col += c2 * exp(-abs(di) * 16.0) * (0.06 / fi) * ex;
  }

  float spot = smoothstep(0.3, 0.75, noise(float2(q.x * 1.6 * Layout.w - t * 0.12, 3.0)));
  float rn = noise(float2(q.x * 26.0 * Layout.w + warp.x * 3.0, t * 0.3));
  float rays = smoothstep(0.45, 1.0, rn) * spot;
  float rayMask = smoothstep(0.0, 0.025, above) * exp(-above * (15.0 - 5.0 * e - 3.0 * Beat));
  col += lerp(c2, c3, 0.3) * rays * rayMask * (0.16 + 0.3 * e + 0.3 * Beat) * ex;
  col += c1 * exp(-above * 5.0) * 0.1 * ex;

  col += c3 * ripEnv * 0.45 * exp(-abs(dy) * 8.0);


  float fx = frag.x / Res.x;
  float fade = 1.0;
  if (Fade.x > 0.0) fade *= lerp(0.4, 1.0, smoothstep(0.0, Fade.x, fx));
  if (Fade.y > 0.0) fade *= lerp(0.6, 1.0, smoothstep(1.0, 1.0 - Fade.y, fx));
  col = base + (col - base) * fade;

  col += c3 * Flash * (0.35 * min(body + core, 1.4) + 0.05 + 0.15 * glow);

  float2 vp = frag / Res - 0.5;
  col *= 1.0 - 0.6 * dot(vp, vp);

  if (Additive > 0.5) col -= base;
  col = Light > 0.5 ? C0.rgb * exp(-col) : 1.0 - exp(-col * 1.45);
  col = pow(max(col, 0.0), float3(0.4545, 0.4545, 0.4545));
  col += (hash(frag + frac(t * 7.0) * 61.0) - 0.5) / 180.0;
  return float4(col, 1.0 - Additive);
}

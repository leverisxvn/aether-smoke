// Aether. One light, a room full of cold smoke, and panels made of the same air.
//
// The smoke has depth because it is worked out in depth. From the far wall to the
// glass there are seven layers, and each one shades the next:
//
//   1 the lamp        one circle of light in a dark room
//   2 threads         thin smoke that hangs in the air, two sheets of it
//   3 the bank        four sheets of heavy smoke, each with its own pace, size
//                     and shadow
//   4 beams           what gets through all of that, seen from the side
//   5 the hand        a light and a wind of its own, inside of the smoke
//   6 dust of ice     points at two distances that catch the light
//   7 the panels      black ice with threads in it, a rim that bends the light,
//                     and a shadow on the bank
//
//   bank, silk  what the smoke looks like at one moment. Two of these moments
//               are always complete, the picture lies between them.
//   weave    the threads, carried by the wind and by the hand
//   stir..   a small incompressible fluid that remembers every gesture
//   carry    the fluid moves a map of coordinates plus freshly emitted smoke
//   stage    all of the layers, half resolution, linear HDR
//   frost    the same light after many scattering events, and the beams
//   sky      the edge of the light at native resolution, the dust, dither
//   condense panels, native resolution
//   letters  what is written on a panel that moves
//   glyph    digits made of the same material
//
// The picture is composed, not grown: a scene is one circle of light in a dark
// room and the smoke that lies in front of it. Colour is linear with a
// square-law transfer, sqrt() on output.
// What changes from frame to frame does not come in constant buffers. The driver
// for Intel graphics looks into those and compiles a shader again, for up to a
// tenth of a second, whenever something in them turns from nothing into something:
// when a panel opens, when the hand comes, when a scene changes.
struct Frame {
    float4 clock_;    // time, dt, beat, boot
    float4 view_;     // native width, height, ui scale, aspect
    float4 pointer_;  // uv, velocity in uv/s
    float4 prior_;    // previous uv, energy, where the light is worked out from
    float4 wave_;     // uv, radius, strength
    float4 veil_;     // clock centre uv, 1/extent
    // air, key, fill, accent. The fourth channel holds the shape of the light:
    // centre uv, radius in screen heights, direction (or -1 for a full disc).
    float4 palA_[4];
    float4 palB_[4];
    float4 burst_[4]; // uv, strength, rise (0 ring .. 1 column)
    float4 still_;    // between two moments, wind at the first, fluid, wind at the second
    float4 cold_;     // depth of the pool in layout units, strength, two curtains
    float4 sill_[2];  // panels that cold smoke pours from, in layout units
    float4 blow_;     // way of the wind, its speed (layout units), gust, uv/s
    float4 solid_[8]; // bodies the air goes around, in layout units
    float4 hull_[2];  // what holds all of them, and how far they turn the air
    float4 firm_[2];  // how much of each body the air has noticed by now
    float4 make_;     // the next moment: its time, its wind, rows of bank and silk.
                      // To a picture: how much of the smoke is gone into the lamp
    float4 lamp_;     // the brightest part of the light, in layout units, and the lean
    float4 tow_;      // a window that somebody drags: its speed in uv/s, how much of
                      // it the air feels, how fast it goes
    float4 held_;     // where it is, in layout units
};
StructuredBuffer<Frame> frame : register(t11);
static const float4 clock = frame[0].clock_;
static const float4 view = frame[0].view_;
static const float4 pointer = frame[0].pointer_;
static const float4 prior = frame[0].prior_;
static const float4 wave = frame[0].wave_;
static const float4 veil = frame[0].veil_;
#define palA frame[0].palA_
#define palB frame[0].palB_
#define burst frame[0].burst_
static const float4 still = frame[0].still_;
static const float4 cold = frame[0].cold_;
#define sill frame[0].sill_
static const float4 blow = frame[0].blow_;
#define solid frame[0].solid_
#define hull frame[0].hull_
#define firm frame[0].firm_
static const float4 make = frame[0].make_;
static const float4 lamp = frame[0].lamp_;
// Where one looks from, -1 to 1. What is near slides against what is far.
static const float2 lean = frame[0].lamp_.zw;
static const float4 tow = frame[0].tow_;
static const float4 held = frame[0].held_;
struct Item {
    float4 quad_;     // drawn rectangle in target pixels
    float4 origin_;   // target origin inside the atlas, target size
    float4 box_;      // centre, half size, in desktop pixels
    float4 look_;     // radius, reveal, heat, density
    float4 place_;    // desktop pixel of the target's corner, seed, morph
    float4 halo_;     // the light on the rim: desktop pixel, power, reach
    float4 way_;      // along the rim at that point, unused, number of the roll
    float4 note_;     // where the ink lies on the desktop, and its size
};
StructuredBuffer<Item> item : register(t12);
static const float4 quad = item[0].quad_;
static const float4 origin = item[0].origin_;
static const float4 box = item[0].box_;
static const float4 look = item[0].look_;
static const float4 place = item[0].place_;
static const float4 halo = item[0].halo_;
static const float4 way = item[0].way_;
static const float4 note = item[0].note_;
SamplerState wrap : register(s0);
SamplerState edge : register(s1);
Texture3D<float> lattice : register(t0);

static const float2 FLOW = float2(192., 108.);
static const float2 MAP = float2(320., 180.);
static const float2 STAGE = float2(960., 600.);
static const float2 FROST = float2(240., 150.);
// The sheets of the bank lie one below the other in one texture.
static const int SHEETS = 4;
static const float2 BANK = float2(960., 288.);
static const float2 SILK = float2(768., 480.);
// The bank is baked that much wider than the screen on each side, and that many
// depths of the pool high.
static const float PAD = 130., TALL = 3.1;

float noise3(float3 p) {
    float3 f = frac(p);
    float3 uv = (floor(p) + f * f * (3. - 2. * f) + 32.5) / 64.;
    return lattice.SampleLevel(wrap, uv, 0) - .5;
}
// Octaves are turned against each other, or the lattice shows as straight edges.
static const float2x2 TURN = float2x2(.8, -.6, .6, .8);
float luma(float3 c) { return dot(c, float3(.25, .6, .15)); }
// Smoke has no colour, and neither has the light. Where the light grazes an edge
// the ice in the air takes it apart: warm on one side, cold on the other, white
// where it is strong. This is the only place in the shell a hue can come from.
float3 prism(float u) {
    float a = saturate(abs(u));
    float3 warm = lerp(float3(1., .50, .20), float3(1., .10, .30), smoothstep(.40, 1., a));
    float3 cool = lerp(float3(.72, .22, 1.), float3(.10, .20, 1.), smoothstep(.30, .95, a));
    return lerp(1., lerp(cool, warm, smoothstep(-.10, .10, u)), smoothstep(.02, .34, a));
}
// Dust of ice. One mote in every cell, at its own height, turning slowly.
float motes(float2 p, float size, float seed) {
    float2 c = floor(p / size);
    float3 h = frac(float3(c.xyx + seed) * float3(.1031, .1030, .0973));
    h += dot(h, h.yzx + 33.33);
    h = frac((h.xxy + h.yzz) * h.zyx);
    float2 at = (c + .22 + .56 * h.xy + .10 * sin(clock.x * (.11 + .23 * h.yz) + h.xy * 40.)) * size;
    float r = length(p - at) * view.z;
    float turn = .5 + .5 * sin(clock.x * (.5 + 1.9 * h.x) + h.y * 50.);
    return step(.52, h.z) * saturate(1.25 - r / (.45 + .75 * h.x)) * turn * turn;
}

// ---------------------------------------------------------------- light --
// How much of the smoke is gone into the lamp. That happens when a game begins and
// ends, so it has shaders of its own: only having it in there costs an Intel chip a third
// of the time it takes for the room. The first light of the day lives there as well.
#ifdef BREATH
#define GONE make.x
#define DAWN make.y
#define VOID
#else
#define GONE 0.
#define DAWN 0.
#endif
// The room is dark. A bead of light breaks out at one point of the circle, runs around
// it both ways, and the rays burst open. Then the smoke comes. `DAWN` are the seconds
// since then, 0 when all of that is over.
static const float OPEN = 1.5;
float spread_() { float u = saturate((DAWN - .22) / OPEN); return u * u * (3. - 2. * u); }
float flash_() { return smoothstep(0., .22, DAWN) * exp(-max(DAWN - .34, 0.) * 2.3); }
// The rays shoot far out and settle.
float surge_() { return smoothstep(.45, 1.15, DAWN) * exp(-max(DAWN - 1.15, 0.) * 1.5); }
float4 shape(float4 pal[4]) { return float4(pal[0].w, pal[1].w, pal[2].w, pal[3].w); }
// x: distance to the circle in screen heights, y: how much this side is lit.
float2 limb(float2 uv, float4 l) {
    float2 a = (uv - l.xy) * float2(view.w, 1.);
    float r = length(a), lit_ = 1.;
    [flatten] if (l.w >= 0.) {
        float s, b;
        sincos(l.w, s, b);
        float on = dot(a / max(r, 1e-4), float2(b, -s));
        // A wide arc is lit around one point, a small ring along half of it.
        lit_ = pow(saturate(on * .5 + .5), 2.4 + 34. * l.z * l.z);
#ifdef BREATH
        [branch] if (DAWN > 0.) {
            // How far along the circle, in heights of the screen, and how far the light is.
            float way_ = acos(clamp(on, -1., 1.)) * l.z, front = spread_() * 1.25 - .02;
            float tip = (way_ - front) / (.022 + .05 * spread_());
            lit_ = lit_ * smoothstep(0., .16, front - way_ + .05)
                + (.25 + lit_) * 1.9 * exp(-tip * tip) * (1. - spread_()) * smoothstep(.10, .30, DAWN);
        }
#endif
    } else {
        // A disc melts into the bank it stands in, light and halo together.
        lit_ = .8 - .72 * smoothstep(-.55, 1., a.y / l.z);
    }
    return float2(r - l.z, lit_);
}
// Which way along the circle, from the point where it is brightest.
float bent(float2 uv, float4 l) {
    float2 a = (uv - l.xy) * float2(view.w, 1.);
    float s, b;
    sincos(max(l.w, 0.), s, b);
    float x = dot(a, float2(-s, -b)) * rsqrt(dot(a, a) + 1e-5);
    return l.w < 0. ? 0. : -x * min(l.z, 1.1) * 1.75;
}
#ifdef VOID
// A hole that light falls into. `l.w` is -2 for it. Around it turns a disc of hot gas,
// seen almost from its edge. Its far side cannot hide behind the hole: the light of it
// is bent over the top, which is the arc that stands there.
bool hole(float4 l) { return l.w < -1.5; }
// Units are radii of the shadow, and the disc leans.
float2 about(float2 uv, float4 l) {
    float2 a = (uv - l.xy) * float2(view.w, 1.) / l.z;
    return float2(a.x * .982 - a.y * .191, a.x * .191 + a.y * .982);
}
// Hot gas on its way around, `rho` from the middle in the direction `n`. What is near
// goes faster, so everything is drawn out into rings. Two pictures of it take turns,
// each is wound up for a while and then begins again unseen.
// `wide` is how much of `rho` one point of the picture covers: rings that are finer
// than that would show as teeth.
float gas(float rho, float2 n, float wide) {
    float2 fine = smoothstep(.95, .30, float2(4.2, 10.5) * wide);
    const float TURN_ = 26.;
    float speed = 2.1 / (rho * sqrt(rho)), sum = 0.;
    [unroll] for (int i = 0; i < 2; i++) {
        float x = clock.x / TURN_ + .5 * i, ph = frac(x), s, c;
        sincos(speed * (ph - .5) * TURN_, s, c);
        float2 m = float2(n.x * c - n.y * s, n.x * s + n.y * c);
        float seed = floor(x) * 5.7 + i * 11.;
        float a = noise3(float3(m * 1.3 + seed, rho * 1.3));
        float b = noise3(float3(m * 2.2 + a * 1.6 - seed, rho * 4.2 + a * 1.5));
        float c2 = noise3(float3(m * 3.7 + b * 1.3 + seed, rho * 10.5));
        sum += (.70 + .95 * a + .62 * b * fine.x + .42 * c2 * fine.y) * (1. - abs(2. * ph - 1.));
    }
    sum = max(sum, 0.);
    float room = smoothstep(1.42, 1.80, rho) * smoothstep(5.6, 2.2, rho) * exp(-(rho - 1.7) * .52) * 1.35;
#ifdef BREATH
    // It is thrown out from the hole when the light comes on.
    [branch] if (DAWN > 0.) room *= smoothstep(0., .9, spread_() * 5.4 + 1.1 - rho);
#endif
    // The side that comes towards us is the brighter one.
    float near = 1. - .30 * n.x;
    return sum * sum * room * near * near * near;
}
float3 pit(float2 uv, float4 l, float3 key, float3 fill) {
    float2 a = about(uv, l);
    float r = length(a);
    float3 c = fill * (.050 * exp(-max(r - 1., 0.) * .55) + .016 * exp(-max(r - 1., 0.) * .16)) * smoothstep(.90, 1.10, r);
    [branch] if (r < 5.8) {
        const float FLAT = .115;
        // The disc itself. Its near half lies in front of the hole.
        float2 d = float2(a.x, a.y / FLAT);
        float rho = length(d);
        float behind = lerp(smoothstep(1.02, 1.12, r), 1., smoothstep(.02, .16, a.y));
        float px = 1. / (STAGE.y * l.z), wide = px * (1. + abs(d.y) / max(rho, .1) / FLAT);
        float hot = 0.;
        [branch] if (rho < 5.6 && rho > 1.40) hot = gas(rho, d / rho, wide) * behind * (1. + .55 * saturate(d.y / rho));
        // Its far half, over the top, and a thin second picture of it below.
        [branch] if (r > 1.02 && r < 2.3) {
            float up = -a.y / r;
            float far = 1.62 + (r - 1.12) * 3.0;
            // Low at the sides it runs into the disc, and lies highest over the top.
            float over = smoothstep(-.10, .55, up) * smoothstep(1.05, 1.15, r);
            float lifted = gas(max(far, 1.5), a / r, 3. * px) * over;
            hot = hot + lifted * (1. - .7 * saturate(hot));
            float low = 1.55 + (r - 1.05) * 12.;
            hot += gas(max(low, 1.5), a / r, 12. * px) * smoothstep(.1, .7, -up) * .30 * smoothstep(1.03, 1.06, r);
        }
        c += lerp(fill, key, saturate(hot * .9 + .15)) * hot * .92;
        c += key * exp(-d.y * d.y * .5) * exp(-abs(a.x) * .42) * .030 * behind * smoothstep(5.8, 3.5, r) * smoothstep(.95, 1.15, r);
    }
    return c;
}
// Where light comes from that passes the hole on its way to us.
float2 pulled(float2 uv, float4 l) {
    float2 k = float2(view.w, 1.), a = (uv - l.xy) * k;
    float r2 = max(dot(a, a), l.z * l.z * .6);
    return uv - a / k * min(l.z * l.z * 1.9 / r2, 1.6) * smoothstep(9., 2., sqrt(r2) / l.z);
}
#endif
// Light spread by the air around the circle. Smooth enough for a coarse grid.
float3 glow(float2 uv, float4 l, float3 key, float3 fill) {
#ifdef VOID
    [branch] if (hole(l)) {
        float3 c = pit(uv, l, key, fill);
#ifdef BREATH
        [branch] if (DAWN > 0.) {
            float r = length(about(uv, l)), far = max(r - 1., 0.) * l.z;
            c = c * smoothstep(.12, .5, DAWN) + key * flash_() * (.34 * exp(-far / .035) + .12 * exp(-far / .20)) * smoothstep(.95, 1.07, r);
        }
#endif
        return c;
    }
#endif
    float2 e = limb(uv, l);
    float d = e.x, disc = l.w < 0. ? 1. : 0.;
    // The body in front of the light stays dark, which makes it a body.
    float o = d < 0. ? lerp(.16 * exp(d / .10), 1., disc) : 1.;
    float a = abs(lerp(d, max(d, 0.), disc));
    float near = .150 * exp(-a / .018) + .075 * exp(-a / .070);
    float3 tint = lerp(1., prism(bent(uv, l)), .28);
    // The corona: streamers of light that stand on the circle, long and short. It
    // is white, and it reaches around to where the circle itself is dark.
    float crown = 0.;
    [branch] if (disc < .5 && d > 0. && d < .60 && l.z < .6) {
        float2 n = normalize((uv - l.xy) * float2(view.w, 1.));
        float t = clock.x * .030;
        // The rays lean and curl a little on their way out.
        float s = d * .55 * noise3(float3(n * 1.7 + 3., t));
        n = float2(n.x - s * n.y, n.y + s * n.x);
        float broad = smoothstep(.22, .80, noise3(float3(n * 2.3 + 11., t)) + .5);
        float fine = smoothstep(.25, .80, noise3(float3(n * 7.5 + 3., t * 1.6)) + .5);
        float hair = noise3(float3(n * 24. + 5., t * 2.2)) + .5;
        float ray = (.25 + broad) * (.20 + fine) * (.45 + 1.1 * hair * hair);
        crown = ray * (.16 * exp(-d / (.030 + .085 * broad)) + .050 * exp(-d / (.10 + .16 * broad * fine)))
            * saturate(d / .010) * smoothstep(0., .30, .60 - d) * (.16 + .84 * e.y);
#ifdef BREATH
        [branch] if (DAWN > 0.) {
            float up = surge_();
            crown = crown * smoothstep(.35, 1.0, DAWN)
                + up * ray * .34 * exp(-d / (.05 + .24 * broad)) * saturate(d / .010) * smoothstep(0., .30, .60 - d) * (.30 + .70 * e.y);
        }
#endif
    }
    float3 sum = (key * near * tint + fill * (.075 * exp(-a / .21) + .020 * exp(-a / .62))) * o * e.y
        + key * crown * (1. + .5 * clock.z);
#ifdef BREATH
    [branch] if (DAWN > 0.) {
        float2 at = (uv - lamp.xy * view.z / view.xy) * float2(view.w, 1.);
        float far = length(at);
        // The body in front of it keeps its shape.
        sum += key * flash_() * (.55 * exp(-far / .045) + .16 * exp(-far / .22)) * (d < 0. ? lerp(.16, 1., disc) : 1.);
    }
#endif
    return sum;
}
// The light itself, with an edge as sharp as the screen.
float3 source(float2 uv, float4 l, float3 key, float3 fill) {
#ifdef VOID
    // The last light that still gets away: a thread around the shadow.
    [branch] if (hole(l)) {
        float2 a = about(uv, l);
        float r = length(a), px = 1. / (view.y * l.z);
        float ring = exp(-abs(r - 1.045) / max(.011, .8 * px)) + .22 * exp(-abs(r - 1.05) / .05);
        // In front of it lies the disc.
        ring *= 1. - .85 * smoothstep(.04, .13, a.y) * smoothstep(.46, .24, a.y);
#ifdef BREATH
        [branch] if (DAWN > 0.) ring *= smoothstep(.0, .3, DAWN) + 3. * flash_();
#endif
        return key * ring * (.78 - .34 * a.x / max(r, 1e-3)) * lerp(1., prism(a.x * .5), .35);
    }
#endif
    float2 e = limb(uv, l);
    float d = max(e.x, 0.), v = saturate((uv.y - l.y) / l.z * .5 + .5);
#ifdef BREATH
    // The bead: too bright to look at, with a thin line through it.
    float3 bead = 0.;
    [branch] if (DAWN > 0. && DAWN < 3.) {
        float2 at = (uv - lamp.xy * view.z / view.xy) * float2(view.w, 1.);
        float r = length(at), f = flash_();
        bead = key * f * (2.6 * exp(-r / .0042) + .55 * exp(-r / .018)
            + .70 * exp(-abs(at.y) / .0011) * exp(-abs(at.x) / (.04 + .15 * f)));
        bead += key * prism(clamp(at.x / (.16 + .10 * f), -1., 1.)) * f * .10 * exp(-abs(at.y) / .0035) * exp(-abs(at.x) / .20);
    }
#endif
    float3 disc = lerp(key, fill, saturate(v * 1.4)) * saturate(.5 - e.x * view.y)
        * .95 * (1. - smoothstep(.06, .80, v));
    float3 rim = key * saturate(.5 + e.x * view.y / 1.4)
        * lerp(lerp(1., prism(bent(uv, l)), .72), 1., saturate(e.y * 1.5 - .5) * exp(-d / .0030))
        * (1.60 * exp(-d / .0022) + .30 * exp(-d / .0090)) * pow(saturate(e.y), .8);
    // The hand carries a gleam along the circle.
    [branch] if (prior.z > .01 && l.w >= 0.) {
        float2 a = (uv - l.xy) * float2(view.w, 1.), b = (pointer.xy - l.xy) * float2(view.w, 1.);
        float far = length(b);
        a /= max(length(a), 1e-4);
        b /= max(far, 1e-4);
        float side = (a.x * b.y - a.y * b.x) * l.z;
        float on = step(0., dot(a, b)) * prior.z * exp(-abs(far - l.z) / .30);
        float wide = .055 + .10 * abs(far - l.z);
        rim += key * lerp(1., prism(side / wide * .55), .85) * on * exp(-side * side / (wide * wide))
            * saturate(.5 + e.x * view.y / 1.4) * (1.25 * exp(-d / .0021) + .20 * exp(-d / .011));
    }
#ifdef BREATH
    rim += bead;
#endif
    return l.w < 0. ? disc : rim;
}
// Where the cold smoke is lit from: the brightest part of the circle.
float2 lamp_(float4 l) {
    float s, b;
    sincos(max(l.w, 0.), s, b);
    return l.w < 0. ? l.xy : l.xy + l.z * float2(b / view.w, -s);
}
// How far a new scene has spread at this point, and the crest of its front.
float2 change(float2 uv) {
    float2 done = float2(1., 0.);
    [branch] if (wave.z > 0.) {
        float reach = length((uv - wave.xy) * float2(view.w, 1.)) + noise3(float3(uv * float2(7., 4.5), clock.x * .1)) * .16;
        float crest = (wave.z - .20 - reach) * 5.;
        done = float2(smoothstep(0., .62, wave.z - reach), wave.w * exp(-crest * crest));
    }
    return done;
}

// ----------------------------------------------------------------- wind --
// Air that meets a body goes around it: the lines of a potential flow past a
// cylinder, stretched to the shape of the panel. Smoke that is looked up along
// these lines parts before a panel, runs over it and closes again behind.
// xy: where the undisturbed air came from. z: the unsteady air in the lee.
// w: how much light a body in front of the smoke leaves.
float4 around_(float2 p) {
    float4 o = float4(0., 0., 0., 1.);
    [branch] if (any(p < hull[1].xy) || any(p > hull[1].zw)) return o;
    [loop] for (int i = 0; i < 8; i++) {
        float2 h = (solid[i].zw - solid[i].xy) * .5;
        float firm_ = firm[i >> 2][i & 3];
        [branch] if (h.x > 2. && firm_ > .004) {
            float2 mid = (solid[i].xy + solid[i].zw) * .5;
            float2 q = (p - mid) / (h + 9.);
            // A long thin body lies in the wind, a tall one stands in it.
            o.xy += firm_ * float2(q.x, -q.y) * (min(h.x, h.y) + 9.) * max(1.01 / max(dot(q, q), 1.) - .01, 0.);
            float lee = q.x * sign(blow.y) - .7;
            o.z += firm_ * saturate(lee * 1.6) * exp(-max(lee, 0.) * 1.1 - q.y * q.y * .9);
            // Its shadow falls away from the lamp.
            float2 far = (mid - lamp.xy) * .035;
            float2 a = max(abs(p - mid - clamp(far, -26., 26.)) - h + 14., 0.);
            float off = max(length(a) - 14., 0.);
            o.w *= 1. - .62 * firm_ * exp(-off * off / 900.);
        }
    }
    o.z = saturate(o.z) * blow.z;
    return o;
}
float within(float2 p) {
    float most = 0.;
    [branch] if (any(p < hull[0].xy) || any(p > hull[0].zw)) return most;
    [loop] for (int i = 0; i < 8; i++) {
        float2 a = min(p - solid[i].xy, solid[i].zw - p);
        most = max(most, saturate(min(a.x, a.y) * .12) * firm[i >> 2][i & 3]);
    }
    return most;
}

// ---------------------------------------------------------------- fluid --
// Velocity is in cells per second. Row 0 is the top of the screen.
Texture2D<float2> velocity : register(t1);
Texture2D<float> pressure : register(t2);
Texture2D<float> diverge : register(t3);
RWTexture2D<float2> velocityOut : register(u0);
RWTexture2D<float> scalarOut : register(u0);
Texture2D<float4> map : register(t4);

// Distance to the segment travelled by the pointer during this step.
float trail(float2 uv, out float2 away) {
    float2 k = float2(view.w, 1.);
    float2 a = (uv - prior.xy) * k, s = (pointer.xy - prior.xy) * k;
    away = a - s * saturate(dot(a, s) / max(dot(s, s), 1e-7));
    return dot(away, away);
}
float curl(int2 c) {
    int2 m = int2(FLOW) - 1;
    return velocity[min(c + int2(1, 0), m)].y - velocity[max(c - int2(1, 0), 0)].y
         - velocity[min(c + int2(0, 1), m)].x + velocity[max(c - int2(0, 1), 0)].x;
}
[numthreads(8, 8, 1)]
void stir(uint3 id : SV_DispatchThreadID) {
    float dt = clock.y;
    int2 c = id.xy;
    float2 uv = (id.xy + .5) / FLOW;
    // What is worked out here is how the air differs from the wind. The wind
    // carries it along, and nothing blows through a panel.
    float body = within(uv * view.xy / view.z);
    float2 wind_ = float2(blow.w * (1. - body), 0.);
    float2 v = velocity.SampleLevel(edge, uv - (velocity[c] / FLOW + wind_) * dt, 0) * exp(-dt * (1.7 + 9. * body));
    // Give back the small rotation that the grid would otherwise swallow.
    float w = curl(c);
    float2 slope = float2(abs(curl(min(c + int2(1, 0), int2(FLOW) - 1))) - abs(curl(max(c - int2(1, 0), 0))),
                          abs(curl(min(c + int2(0, 1), int2(FLOW) - 1))) - abs(curl(max(c - int2(0, 1), 0))));
    slope /= length(slope) + .4;
    v += dt * 1.6 * float2(slope.y, -slope.x) * w * .5;
    float4 m = map.SampleLevel(edge, uv, 0);
    v.y -= dt * 24. * min(m.z, 1.4);
    v.x += dt * (26. + 60. * blow.z) * min(m.z, 1.) * noise3(float3(uv * float2(11., 7.), clock.x * .55));
    float2 away;
    float r2 = trail(uv, away);
    float hold = prior.z * exp(-r2 / .0050);
    v += (pointer.zw * FLOW * .34 - v) * hold * saturate(dt * 18.) * saturate(length(pointer.zw) * 4.);
    // A window in somebody's hand is a body that moves: the air in front of it has to go
    // around it, and the air behind follows.
    [branch] if (tow.z > 0.) {
        float2 q = uv * view.xy / view.z;
        float2 in_ = min(q - held.xy, held.zw - q);
        v = lerp(v, tow.xy * FLOW, saturate(1. + min(in_.x, in_.y) / 26.) * tow.z * saturate(dt * 30.));
    }
    [unroll] for (int i = 0; i < 4; i++) {
        float2 d = (uv - burst[i].xy) * float2(view.w, 1.);
        float r = dot(d, d);
        float2 dir = lerp(d * rsqrt(r + 1e-4), float2(d.x * -2., -1.), burst[i].w);
        v += dir * burst[i].z * dt * exp(-r / lerp(.0035, .0016, burst[i].w));
    }
    float2 rim = saturate(min(uv, 1. - uv) * FLOW * .5);
    velocityOut[id.xy] = clamp(v, -260., 260.) * rim.x * rim.y;
}
[numthreads(8, 8, 1)]
void split(uint3 id : SV_DispatchThreadID) {
    int2 c = id.xy, m = int2(FLOW) - 1;
    scalarOut[id.xy] = .5 * (velocity[min(c + int2(1, 0), m)].x - velocity[max(c - int2(1, 0), 0)].x
                           + velocity[min(c + int2(0, 1), m)].y - velocity[max(c - int2(0, 1), 0)].y);
}
[numthreads(8, 8, 1)]
void relax(uint3 id : SV_DispatchThreadID) {
    int2 c = id.xy, m = int2(FLOW) - 1;
    float sum = pressure[min(c + int2(1, 0), m)] + pressure[max(c - int2(1, 0), 0)]
              + pressure[min(c + int2(0, 1), m)] + pressure[max(c - int2(0, 1), 0)];
    scalarOut[id.xy] = (sum - diverge[c]) * .25;
}
[numthreads(8, 8, 1)]
void project(uint3 id : SV_DispatchThreadID) {
    int2 c = id.xy, m = int2(FLOW) - 1;
    velocityOut[id.xy] = velocity[c] - .5 * float2(
        pressure[min(c + int2(1, 0), m)] - pressure[max(c - int2(1, 0), 0)],
        pressure[min(c + int2(0, 1), m)] - pressure[max(c - int2(0, 1), 0)]);
}
// xy: where this parcel came from, relative to here. It slowly forgets.
// z: smoke emitted by the user. w: how hot, or how recent, that smoke is.
RWTexture2D<float4> mapOut : register(u0);
[numthreads(8, 8, 1)]
void carry(uint3 id : SV_DispatchThreadID) {
    float dt = clock.y;
    float2 uv = (id.xy + .5) / MAP;
    float2 v = velocity.SampleLevel(edge, uv, 0) / FLOW;
    float2 wind_ = float2(blow.w * (1. - within(uv * view.xy / view.z)), 0.);
    float4 m = map.SampleLevel(edge, uv - (v + wind_) * dt, 0);
    m.xy = (m.xy - v * dt) * exp(-dt * 1.15);
    m.zw *= exp(-dt * float2(.95, 1.9));
    float2 away;
    float r2 = trail(uv, away);
    float speed = saturate(length(pointer.zw) * .9);
    float add = prior.z * speed * speed * exp(-r2 / .0014) * dt * 2.2;
    [unroll] for (int i = 0; i < 4; i++) {
        float2 d = (uv - burst[i].xy) * float2(view.w, 1.);
        add += burst[i].z * dt * .006 * exp(-dot(d, d) / lerp(.0011, .00055, burst[i].w));
    }
    // What it leaves behind: vapour that tears off at its edges.
    [branch] if (tow.w > .02) {
        float2 q = uv * view.xy / view.z, mid = (held.xy + held.zw) * .5, half_ = (held.zw - held.xy) * .5;
        float2 k = abs(q - mid) - half_;
        float off = length(max(k, 0.)) + min(max(k.x, k.y), 0.);
        float lee = saturate(.25 - 1.1 * dot((q - mid) / max(half_, 1.), tow.xy) / max(length(tow.xy), 1e-3));
        float torn = saturate(.35 + 1.9 * noise3(float3(q * .021, clock.x * 1.3)));
        add += tow.z * saturate(tow.w * 1.5) * lee * torn * exp(-off * off / 700.) * dt * 11.;
    }
    m.z = min(m.z + add, 1.6);
    m.w = min(m.w + add * 1.4, 1.);
    mapOut[id.xy] = m;
}

// ---------------------------------------------------------------- stage --
RWTexture2D<float4> stageOut : register(u0);

// Quadratic B-spline from four bilinear taps, so that a coarse displacement
// never prints its own grid onto thin filaments.
float4 soften(Texture2D<float4> t, float2 uv, float2 size) {
    float2 p = uv * size - .5, i = floor(p), f = p - i;
    float2 w0 = (1. - f) * (1. - f) * (1. - f) / 6., w3 = f * f * f / 6.;
    float2 w1 = (4. - 6. * f * f + 3. * f * f * f) / 6., w2 = 1. - w0 - w1 - w3;
    float2 g0 = w0 + w1, g1 = w2 + w3;
    float2 a = (i - .5 + w1 / g0) / size, b = (i + 1.5 + w3 / g1) / size;
    return g0.y * (g0.x * t.SampleLevel(edge, float2(a.x, a.y), 0) + g1.x * t.SampleLevel(edge, float2(b.x, a.y), 0))
         + g1.y * (g0.x * t.SampleLevel(edge, float2(a.x, b.y), 0) + g1.x * t.SampleLevel(edge, float2(b.x, b.y), 0));
}
Texture2D<float2> wind : register(t3);
// Cold smoke. It is heavier than air: it spills over the edges of a panel, runs
// down its sides, and rolls out along the floor like the vapour of dry ice.
// The third value is the bank that piles up where a curtain meets the floor.
float3 pours(float2 p, float torn) {
    float3 w = 0.;
    float foot = view.y / view.z;
    [unroll] for (int i = 0; i < 2; i++) {
        float4 r = sill[i];
        // A curtain is thin where it starts and widens on its way down. The
        // further it has fallen, the further the wind has taken it.
        float down = saturate((p.y - lerp(r.y, r.w, .30)) / max(foot - lerp(r.y, r.w, .30), 1.));
        float x = p.x - blow.y * down * down * 2.4;
        float out_ = max(max(r.x - x, x - r.z), 0.);
        float wide = lerp(26., 150., down * down) * (1. + torn);
        float side = out_ / wide;
        w[i] = cold[2 + i] * smoothstep(0., .75, down) * exp(-side * (.6 + side));
        float far = out_ / 210.;
        w.z = max(w.z, cold[2 + i] * exp(-far * far));
    }
    return w;
}
// Billows of one sheet of vapour, coarse and complete. The large ones carry the
// small ones along. A folded octave has round heads and sharp creases, which is
// how cold vapour boils where warm air touches it.
float puff_(float n) { return .30 - abs(n) * 1.55; }
float2 coarse(float2 w, float t) {
    float a = noise3(float3(w, t));
    float b = puff_(noise3(float3(mul(TURN, w) * 2.1 + a * 1.3, t * 1.7 + 7.)));
    return float2(a, b);
}
// How each sheet differs, from the far wall (0) to the glass (1).
float pace(float z) { return lerp(.50, 1.30, z); }
float crest(float z) { return cold.x * lerp(1.42, .62, z); }
float2 weft(float z) { return lerp(float2(.0056, .0118), float2(.0030, .0050), z); }
float2 swirl(float2 w, float z);
// The bank itself rolls: turning air has wound it up before it boils. Returns the
// coarse shape and moves `w` to where that smoke came from.
float rolls(inout float2 w, float t) {
    w += swirl(w * .85, t) * .62;
    float a = noise3(float3(w, t));
    w += swirl(w * 1.9 + 3.1, t * 1.5) * .20;
    float b = puff_(noise3(float3(mul(TURN, w) * 1.9, t * 1.7 + 7.)));
    return a * 1.25 - b * .52;
}

// One moment of the bank. x: how dense, y: how much light gets there.
RWTexture2D<unorm float2> bankOut : register(u0);
[numthreads(8, 8, 1)]
void bank(uint3 id : SV_DispatchThreadID) {
    uint2 c = uint2(id.x, id.y + (uint)make.z * 8);
    int i = c.y / (uint)BANK.y;
    if (i >= SHEETS) return;
    float2 uv = float2(c.x + .5, c.y % (uint)BANK.y + .5) / BANK;
    float z = i / (SHEETS - 1.), t = make.x * (.030 + .008 * i) + i * 2.3;
    float2 p = float2(uv.x * (view.x / view.z + 2. * PAD) - PAD, 0.);
    float up = (1. - uv.y) * cold.x * TALL;
    float side = abs(p.x * view.z / view.x - .5) * 2.;
    float top = crest(z) * (.84 + .50 * side * side), h = up / top;
    float2 res = 0.;
    [branch] if (h < 2.1) {
        // Tops run ahead of the foot, far sheets are seen from the side.
        float2 at = float2(p.x - make.y * pace(z) - clamp(up, 0., 240.) * blow.y * .014, -up);
        float2 w = at * weft(z) + float2(i * 13.7, i * 5.1 + make.x * .005);
        float n = rolls(w, t);
        // Folds inside of the bank, drawn out along its foot.
        float seam = noise3(float3(w * float2(.9, 2.3) + n * 1.1 + 17., t * 1.3));
        float2 w2 = mul(TURN, w) * 3.9 + n * .9;
        float c1 = puff_(noise3(float3(w2, t * 2.6 + 3.)));
        float c2 = puff_(noise3(float3(mul(TURN, w2) * 2.1 + c1 * .9, t * 3.4 + 1.)));
        float fold = c1 * .30 + c2 * .15;
        float d = saturate((1.02 - h + (n - fold) * 1.02) / lerp(1.30, .95, z));
        // Wisps over the crest, where the wind takes the tops apart.
        float wisp = exp(-abs(noise3(float3(w * float2(1.5, 2.6) + n, t * 1.8 + 11.))) * 13.);
        d = max(d, saturate((1.50 - h + n * 1.1) * .75) * wisp * .34);
        [branch] if (d > .004) {
            // Light has to come through the smoke between here and the lamp.
            float2 away = lamp.xy - float2(p.x, view.y / view.z - up);
            float2 way_ = away / (length(away) + 60.);
            float through = 0., far = 0.;
            [unroll] for (int k = 1; k <= 4; k++) {
                far = 7. * k * k * lerp(.75, 1.25, z);
                float2 s = way_ * far;
                float2 ab = coarse(w + s * weft(z), t);
                float rise = (up - s.y) / top;
                through += saturate((1.02 - rise + ab.x * 1.25 - ab.y * .62) / 1.1) * (k * 2. - 1.);
            }
            // The folds themselves keep light from their creases.
            float crease = saturate(.52 - 1.7 * fold + .34 * n);
            float edge_ = exp(-abs(seam) * 9.) * saturate(1.3 - h);
            res.y = exp(-through * lerp(.12, .19, z)) * lerp(.34, 1.22, crease)
                * (1. - .52 * saturate(.5 - seam * 2.2) * saturate(1.5 - h)) + edge_ * .20 * crease;
        }
        res.x = d;
    }
    // Steps of eight bits would show as contours in the dark.
    float grit = frac(52.9829189 * frac(dot(float2(c), float2(.06711056, .00583715)))) - .5;
    bankOut[c] = saturate(res + grit / 255. * (res > 0.));
}

// Air that turns without piling up anywhere: along the slopes of a noise.
float2 swirl(float2 w, float z) {
    const float e = .35;
    float a = noise3(float3(w, z));
    return float2(noise3(float3(w.x, w.y + e, z)) - a, a - noise3(float3(w.x + e, w.y, z))) / e;
}
// Smoke that is drawn out by turning air ends as sheets. Seen from the edge they
// are threads: bright on one side, and a soft veil on the other.
// x: how far across the sheet, y: which of its folds. `w` moves along with the air.
float2 fold_(inout float2 w, float t, float thin) {
    w += swirl(w * .62, t) * .74;
    w += swirl(w * 1.55 + 4.7, t * 1.6) * .27;
    // Drawn out along the wind, so that the folds run on instead of closing.
    float n = noise3(float3(w * float2(.42, 1.9), t * .8 + 2.));
    float lean = noise3(float3(w * .8 + 21., t));
    return float2(n, n * thin * 2.3 + lean * 5.);
}
// `size`: one texel. A fold that is thinner than that would show as beads.
float thread(float2 w, float t, float thin, float2 size) {
    float2 right = w + float2(size.x, 0.), below = w + float2(0., size.y);
    float2 f = fold_(w, t, thin);
    float over = smoothstep(-.06, .34, noise3(float3(w * float2(.34, .62) + 9.1, t * .7)));
    [branch] if (over <= 0.) return 0.;
    float steep = length(float2(fold_(right, t, thin).y, fold_(below, t, thin).y) - f.y);
    float n = f.x;
    // One sheet has many folds. They lie side by side, close together where the
    // air is drawn out and wide apart where it rests, and fade towards one side.
    float comb = .5 + .5 * cos(f.y);
    comb *= comb;
    comb = lerp(.22, comb * comb * comb, exp(-steep * steep * 1.6));
    float wide = n > 0. ? exp(-n * thin * .20) : exp(n * thin * .85);
    return over * wide * (.20 + .80 * comb);
}
// The slow swell that the threads hang in. So wide that nothing is won by keeping it.
// `far`: where on the far sheet.
float2 swells(float2 far, float t) {
    float swell = noise3(float3(far * float2(.0019, .0052), t * .022));
    return .5 + float2(swell, noise3(float3(far * float2(.0012, .0105) + swell * .6, t * .018 + 9.)));
}
// One moment of the threads: two sheets.
RWTexture2D<unorm float2> silkOut : register(u0);
[numthreads(8, 8, 1)]
void silk(uint3 id : SV_DispatchThreadID) {
    uint2 c = uint2(id.x, id.y + (uint)make.w * 8);
    if (c.y >= (uint)SILK.y) return;
    float2 room = view.xy / view.z;
    float2 p = (c + .5) / SILK * (room + 2. * PAD) - PAD;
    float t = make.x;
    float2 far = p - float2(make.y * .42, 0.), near = p - float2(make.y * .74, 0.);
    float2 texel = (room + 2. * PAD) / SILK;
    float a = thread(far * float2(.0058, .0088), t * .040, 19., texel * float2(.0058, .0088));
    float b = thread(near * float2(.0098, .0128) + 31., t * .055, 15., texel * float2(.0098, .0128));
    silkOut[c] = float2(a, b);
}
Texture2D<float2> bankA : register(t6);
Texture2D<float2> bankB : register(t7);
Texture2D<float2> silkA : register(t8);
Texture2D<float2> silkB : register(t9);
Texture2D<float4> silks : register(t10);

// The threads as they are now: between two moments, where the wind has carried
// them, turned by the hand and parted by the panels.
RWTexture2D<unorm float4> weaveOut : register(u0);
// Only the rows that somebody will see are worked out. They begin at `prior.w`.
// The light is the last to go, and burns brighter while it is fed. At the first light
// of the day it is there before the smoke is.
float fed(float gone) {
    float it = (1. + 1.1 * gone) * (1. - smoothstep(.62, .97, gone));
    return DAWN > 0. ? 1. + .35 * surge_() : it;
}
uint2 from_(uint2 id, float rows) { return uint2(id.x, id.y + (uint)(prior.w * rows / 8. + .01) * 8); }
[numthreads(8, 8, 1)]
void weave(uint3 id : SV_DispatchThreadID) {
    id.xy = from_(id.xy, SILK.y);
    if (id.y >= (uint)SILK.y) return;
    float2 uv = (id.xy + .5) / SILK, room = view.xy / view.z;
    float2 p = uv * room;
    [branch] if (still.z > 0.) p += map.SampleLevel(edge, uv, 0).xy * room;
    p += around_(p).xy;
    float2 k = 1. / (room + 2. * PAD);
    float2 a = 0.;
    [unroll] for (int i = 0; i < 2; i++) {
        float ran = blow.x - (i ? still.w : still.y);
        float2 far = (p + PAD - float2(ran * .42, 0.)) * k, near = (p + PAD - float2(ran * .74, 0.)) * k;
        float2 v = i ? silkB.SampleLevel(edge, far, 0) : silkA.SampleLevel(edge, far, 0);
        v.y = i ? silkB.SampleLevel(edge, near, 0).y : silkA.SampleLevel(edge, near, 0).y;
        a += v * (i ? still.x : 1. - still.x);
    }
    weaveOut[id.xy] = float4(a, swells(p - float2(blow.x * .42, 0.), clock.x));
}

// A sheet of the bank at one point, between its two moments.
float2 sheet(float2 p, int i) {
    float2 a = 0.;
    float x = (p.x + PAD) / (view.x / view.z + 2. * PAD), way_ = pace(i / (SHEETS - 1.)) / (view.x / view.z + 2. * PAD);
    float y = clamp(1. - (view.y / view.z - p.y) / (cold.x * TALL), .5 / BANK.y, 1. - .5 / BANK.y);
    y = (i + y) / SHEETS;
    a += bankA.SampleLevel(edge, float2(x - (blow.x - still.y) * way_, y), 0) * (1. - still.x);
    a += bankB.SampleLevel(edge, float2(x - (blow.x - still.w) * way_, y), 0) * still.x;
    return a;
}
// All of the heavy smoke, from the far wall to the glass. Light comes from
// behind, so every sheet stands in the shade of the ones it covers, and its thin
// edges burn. `hand`: direction to the hand and its light.
float4 chill(float2 p, float3 falls, float t, float3 ice, float3 shade, float3 dim, float3 hand) {
    float up = view.y / view.z - p.y, fall = max(falls.x, falls.y);
    float4 sum = 0.;
    float light = 1.;
    [loop] for (int i = 0; i < SHEETS; i++) {
        float z = i / (SHEETS - 1.);
        float2 g = 0.;
        float relief = 0.;
        float2 q = p + lean * lerp(float2(5., 1.), float2(34., 5.), z);
        [branch] if (cold.y > 0. && up < crest(z) * 2.82) {
            g = sheet(q, i);
            // A light in the smoke shows its shape: bright where it faces the hand.
            [branch] if (hand.z > .01 && g.x > .01)
                relief = saturate(.32 + 2.4 * (g.x - sheet(q + hand.xy * 9., i).x)) * g.x;
        }
        [branch] if (fall > .01 && i > 0 && i < 3) {
            float size = lerp(1.35, .80, z);
            float2 w = float2((p.x - blow.y * 1.2) * .0088 * size + i * 7.3, (p.y - t * (15. + 6. * i)) * .0094 * size);
            float s = t * .06 + i * 1.7;
            // The same rolling smoke as the bank it runs into.
            w += swirl(w * .85, s) * .70;
            float n = noise3(float3(w, s));
            w += swirl(w * 1.9 + 3.1, s * 1.5) * .22;
            float fold = puff_(noise3(float3(mul(TURN, w) * 2.2 + n * .8, s * 1.7 + 7.)));
            float pour = saturate((fall * 1.10 - .50 + n * 1.10 - fold * .55) / 1.10) * lerp(.30, 1., saturate(1. - up / (cold.x * 2.2)));
            // Where both are as dense as each other the light goes over from one
            // to the other. A choice between them would show as a torn edge.
            float over_ = saturate((pour - g.x) * 2.6 + .5);
            [branch] if (over_ > 0. && pour > 0.) {
                float lit_ = n - noise3(float3(w + float2(.16, -.12), s));
                float own = saturate(.44 + 1.5 * lit_ - .75 * fold + .20 * n);
                g = float2(max(g.x, pour), lerp(g.y, own, over_));
            }
        }
        float d = g.x;
        float a = d * d * (3. - 2. * d) * lerp(.62, .90, z);
        // Thin smoke with the light behind it is brighter than a dense fold.
        float line_ = d * (1. - d) * 4.;
        float sun = g.y * light;
        float3 c = shade + ice * sun * (.34 + .26 * (1. - d) + .62 * line_ * line_) * lerp(1.10, .86, z);
        // Far away there is more air in between.
        c = lerp(c, dim, .34 * (1. - z) * (1. - z));
        c += relief * hand.z;
        sum = float4(sum.rgb * (1. - a) + c * a, 1. - (1. - sum.a) * (1. - a));
        light *= 1. - .60 * a;
    }
    // Breath of cold air over the bank, too thin to have a shape.
    float thin = saturate(1. - up / (cold.x * (2.7 + 1.4 * falls.z)));
    float breath = cold.y * .20 * thin * thin * thin * (1. - sum.a);
    sum.rgb += lerp(shade, ice, .26) * breath;
    sum.a += breath;
    return sum;
}
// The room breathes in: all of the smoke is drawn into the lamp, which stays where it
// is and goes out last. The other way round it comes back. Strands come first, the air
// turns around the lamp, and what is far away has the longest way.
// Takes a place to the one its smoke comes from, and returns how much of it is there.
float breath(inout float2 uv, float gone) {
    float2 k = float2(view.w, 1.), home = lamp.xy * view.z / view.xy, e = (uv - home) * k;
    float r = length(e), pull = gone * gone * (3. - 2. * gone);
    float2 w = e * 2.3 + float2(0., clock.x * .05);
    w += swirl(w * .8, gone * .9) * .45;
    float n = noise3(float3(w, gone * 1.2)), fine = noise3(float3(w * 2.9 + n, gone * 2.2 + 5.));
    float turn = pull * (1.5 + 1.4 * n) * exp(-r * 1.3), s, c;
    sincos(turn, s, c);
    e = float2(e.x * c - e.y * s, e.x * s + e.y * c) * (1. + pull * (1.1 + n * 1.2));
    float front = lerp(2.9, -.55, pull);
    uv = home + e / k;
    // Below the floor and beside the room there was none to come from.
    float2 out_ = max(abs(uv - .5) - float2(.53, .47) - n * .05, 0.) * float2(9., 6.5);
    float room = lerp(1., exp(-dot(out_, out_) * 5.), min(pull * 9., 1.));
    // Smoke does not end at a line. It thins out where its folds are thin already.
    return room * smoothstep(0., .85, front - r + (n * 1.5 + fine * .8) * min(pull * 5., 1.));
}
#ifdef BREATH
// In the morning it floods the room: it wells up from the floor, in waves of its own,
// and the threads show where the light has got to.
float flood(inout float2 uv) {
    float since = max(DAWN - .50, 0.), k = saturate(1. - since / 2.6);
    float low = k * k * k * .46;
    float n = noise3(float3(uv.x * 3.1 + 5., uv.y * 1.3, clock.x * .16));
    float2 w = uv * float2(5.2, 4.1) + float2(0., clock.x * .12);
    float2 s = swirl(w, clock.x * .10);
    float2 e = (uv - lamp.xy * view.z / view.xy) * float2(view.w, 1.);
    uv += float2(s.x * .22, -1. - n * 1.5 + s.y * .30) * low;
    return smoothstep(0., .55, since * (.55 + .55 * since) - length(e) + n * .7);
}
#endif
[numthreads(8, 8, 1)]
void stage(uint3 id : SV_DispatchThreadID) {
    id.xy = from_(id.xy, STAGE.y);
    if (id.y >= (uint)STAGE.y) return;
    float2 uv = (id.xy + .5) / STAGE;
    float2 k = float2(view.w, 1.);
    float4 m = 0.;
    [branch] if (still.z > 0.) m = soften(map, uv, MAP);
    float2 there = uv;
    float left = 1.;
#ifdef BREATH
    [branch] if (DAWN > 0.) left = flood(there);
    else if (GONE > 0.) left = breath(there, GONE);
#endif
    float2 q = there + m.xy;
    float2 turn = change(uv);

    float3 air = lerp(palA[0], palB[0], turn.x).rgb;
    float3 key = lerp(palA[1], palB[1], turn.x).rgb;
    float3 fill = lerp(palA[2], palB[2], turn.x).rgb;
    float3 accent = lerp(palA[3], palB[3], turn.x).rgb;

    // A dark room, a little lighter towards the floor.
    float3 c = air * (.34 + .90 * uv.y * uv.y) * left;
    float3 g = glow(uv, shape(palB), palB[1].rgb, palB[2].rgb);
    float2 from = lamp_(shape(palB));
    [branch] if (turn.x < 1.) {
        g = lerp(glow(uv, shape(palA), palA[1].rgb, palA[2].rgb), g, turn.x);
        from = lerp(lamp_(shape(palA)), from, turn.x);
    }
    g *= fed(GONE);
    float2 cp = q * view.xy / view.z;
    float t = clock.x;
    float4 past = around_(cp);
    [branch] if (past.z > .01) {
        // Behind a panel the air tumbles.
        float2 w = (cp - float2(blow.x, 0.)) * .012;
        past.xy += past.z * 46. * float2(noise3(float3(w, t * .35)), noise3(float3(w.yx + 9., t * .35)));
    }
    cp += past.xy;
    float2 pd = (uv - pointer.xy) * k;
    float lampd = prior.z * exp(-dot(pd, pd) * 20.);

    float night = 1.;
#ifdef VOID
    [branch] if (hole(shape(palB)) || turn.x < 1. && hole(shape(palA))) {
        float4 l = hole(shape(palB)) ? shape(palB) : shape(palA);
        float here = hole(shape(palB)) ? turn.x : 1. - turn.x;
        there = lerp(there, pulled(there, l), here);
        night = lerp(1., smoothstep(.93, 1.08, length(about(uv, l))), here);
        c *= night;
    }
#endif
    // Thin smoke in front of the light. It is what makes the air visible.
    float4 f = soften(silks, there + lean * float2(.0050, .0036), SILK);
    float low = smoothstep(.10, .84, there.y);
    float swell = f.z - .5, band = f.w - .5;
    float veils = saturate((.12 + swell * 1.15) * (.30 + .70 * low) + max(band * 1.7 - .08, 0.) * low);
    float line_ = f.x * smoothstep(-.24, .22, swell) + f.y * .55 * smoothstep(-.10, .30, band);
    veils *= left * night;
    line_ *= left * night;
    c += g * (1. + 1.4 * swell) * (1. - .35 * veils);
    c += (fill * .05 + g * 1.6) * veils * veils * .55;
    c += (fill * .060 + g * 2.4) * line_ * (.55 + .45 * low);

    // Music does not move the picture. It is the lamp that breathes.
    c += g * clock.z * .45;
    c += accent * (lampd * (.003 + .020 * veils + .050 * line_) + turn.y * .020);
    // Smoke set free by the hand is a soft puff of the same air.
    float puff = m.z * saturate(.50 + 1.1 * swell + .75 * f.y);
    c += lerp(fill, accent, .5) * puff * .060;

    float torn = 0.;
    [branch] if (max(cold.z, cold.w) > .01) {
        // Threads of different length, so that a curtain never has a straight hem.
        float2 w = float2((cp.x - blow.y * 1.2) * .011, (cp.y - t * 18.) * .0085);
        torn = noise3(float3(w, t * .09));
        torn = torn * .95 + .45 * noise3(float3(w * 2.7 + torn, t * .16));
    }
    float clear = 1. - .80 * veils * low;
    float3 falls = pours(cp - past.xy, clamp(torn, -.72, .8));
    [branch] if (max(falls.x, falls.y) > .01
        || cold.y > 0. && view.y / view.z - cp.y < cold.x * max(TALL, 2.7 + 1.4 * falls.z)) {
        // The bank is as bright as the light above it, and loses itself in the
        // dark at both ends of the room.
        float2 away = (uv - from) * k * float2(1., .72);
        float reach = exp(-dot(away, away) * 1.25);
        float power = .17 + 1.55 * reach + .55 * lampd + .12 * clock.z + .30 * max(falls.x, falls.y);
        float3 ice = lerp(accent, 1., .45) * power * past.w;
        float3 shade = (lerp(fill, accent, .30) * (.016 + .045 * reach) + air * .55) * past.w;
        float2 hand = pointer.xy * view.xy / view.z - cp;
        float3 near = float3(hand / (length(hand) + 24.), lampd * .42);
        float4 fog = chill(cp, falls, t, ice, shade, g * .55 + air, near) * left;
        c = c * (1. - fog.a) + fog.rgb;
        clear *= 1. - fog.a;
    }

    // Keep the free-standing text legible without drawing a box around it.
    float2 vd = (uv - veil.xy) * veil.zw;
    float quiet = 1. - smoothstep(.35, 1.25, length(vd));
    float cap = .045 * pow(133., 1. - quiet);
    float l = luma(c);
    c *= cap / (cap + max(0., l - cap * .35));
    // Nor does the edge of a light that was carried there cut through it.
#ifdef VOID
    // The thread around a hole is bright right beside the darkness.
    if (hole(shape(palB))) l = max(l, .034);
#endif
    clear *= 1. - .93 * quiet * smoothstep(.012, .034, l);
    stageOut[id.xy] = float4(c, clear) * clock.w;
}
Texture2D<float4> lit : register(t2);
Texture2D<float4> scattered : register(t3);
RWTexture2D<float4> lightOut : register(u0);
[numthreads(8, 8, 1)]
void frost(uint3 id : SV_DispatchThreadID) {
    id.xy = from_(id.xy, FROST.y);
    if (id.y >= (uint)FROST.y) return;
    float2 uv = (id.xy + .5) / FROST;
    float2 px = 1. / STAGE;
    float3 c = 0.;
    // Four bilinear taps average exactly the 4 x 4 texels under this one.
    [unroll] for (int i = 0; i < 4; i++)
        c += lit.SampleLevel(edge, uv + float2(i & 1 ? 1. : -1., i & 2 ? 1. : -1.) * px, 0).rgb;
    // How much of the way to the lamp is free. Smoke in it leaves a dark beam.
    float2 way_ = lamp.xy * view.z / view.xy - uv;
    float far = length(way_ * float2(view.w, 1.));
    way_ *= min(1., .62 / max(far, .001));
    float dust = frac(52.9829189 * frac(dot(float2(id.xy), float2(.06711056, .00583715))));
    float beam_ = 0., sum = 0.;
    [loop] for (int j = 0; j < 18; j++) {
        float x = (j + dust) / 18., w = 1. - .72 * x;
        beam_ += lit.SampleLevel(edge, uv + way_ * x, 0).a * w;
        sum += w;
    }
    lightOut[id.xy] = float4(c * .25, beam_ / sum);
}
[numthreads(8, 8, 1)]
void haze(uint3 id : SV_DispatchThreadID) {
    float2 uv = (id.xy + .5) / FROST, px = 1. / FROST;
    float4 c = lit.SampleLevel(edge, uv, 0) * float4(.10, .10, .10, .16);
    // A golden spiral covers a wide disc once, without rings or crosses.
    [unroll] for (int i = 0; i < 16; i++) {
        float s, b, r = sqrt((i + .7) / 16.);
        sincos(i * 2.39996, s, b);
        float4 v = lit.SampleLevel(edge, uv + float2(b, s) * r * 6.2 * px, 0);
        c += v * float4((float3)((.9 / 16.) * (1.32 - .60 * r * r)), .84 / 16.);
    }
    lightOut[id.xy] = c;
}

// --------------------------------------------------------------- output --
float4 cover(uint i : SV_VertexID) : SV_Position {
    float2 t = float2(i & 1, i >> 1);
    float2 p = (quad.xy + t * quad.zw) / origin.zw;
    return float4(p.x * 2. - 1., 1. - p.y * 2., 0., 1.);
}
// Static, so that slow scenes do not shimmer. Removes the 8-bit contours
// that a dark gradient shows on every large screen.
float3 finish(float3 c, float2 p) {
    float n = frac(52.9829189 * frac(dot(p, float2(.06711056, .00583715))));
    return sqrt(max(c, 0.)) + (n - .5) / 255.;
}
typedef min16float3 Colour;
Colour sharp(float2 uv) {
    float2 p = uv * STAGE - .5, i = floor(p);
    min16float2 f = min16float2(p - i);
    min16float2 w0 = f * (-.5 + f * (1. - .5 * f)), w3 = f * f * (-.5 + .5 * f);
    min16float2 w1 = 1. + f * f * (-2.5 + 1.5 * f), w2 = 1. - w0 - w1 - w3, w = w1 + w2;
    float2 mid = (i + .5 + w2 / w) / STAGE, a = (i - .5) / STAGE, b = (i + 2.5) / STAGE;
    Colour c = Colour(lit.SampleLevel(edge, mid, 0).rgb) * (w.x * w.y)
        + Colour(lit.SampleLevel(edge, float2(mid.x, a.y), 0).rgb) * (w.x * w0.y)
        + Colour(lit.SampleLevel(edge, float2(mid.x, b.y), 0).rgb) * (w.x * w3.y)
        + Colour(lit.SampleLevel(edge, float2(a.x, mid.y), 0).rgb) * (w0.x * w.y)
        + Colour(lit.SampleLevel(edge, float2(b.x, mid.y), 0).rgb) * (w3.x * w.y);
    return max(c / (w.x * w.y + w.x * (w0.y + w3.y) + w.y * (w0.x + w3.x)), 0.);
}
// `look` takes a pixel of this screen to one of the desktop. Other screens may be of
// another size.
float4 sky(float4 pos : SV_Position) : SV_Target {
    float2 q = pos.xy - origin.xy, p = q * look.xy + look.zw;
    float2 uv = p / view.xy;
    float4 base = lit.SampleLevel(edge, uv, 0);
    float3 c = base.rgb;
    // Most of the screen is a slow gradient, where both filters agree.
    [branch] if (luma(c) > .010) c = sharp(uv);
    float2 turn = change(uv);
    float3 s = 0.;
    float4 here = shape(palB);
    float far = limb(uv, here).x;
#ifdef BREATH
    // The line through the first light is longer than the light is wide.
    if (DAWN > 0. && DAWN < 3.) far = min(far, 0.);
#endif
    bool near = far < .075 && (here.w < 0. || far * view.y > -1. || DAWN > 0.);
#ifdef VOID
    // Only a thread of it is drawn here, the rest came with the room.
    if (hole(here)) near = abs(far) < .05;
#endif
    [branch] if (near) s = source(uv, here, palB[1].rgb, palB[2].rgb);
    [branch] if (turn.x < 1.) s = lerp(source(uv, shape(palA), palA[1].rgb, palA[2].rgb), s, turn.x);
    c += s * base.a * fed(GONE);
    // Light that found a way through the smoke, seen from the side.
    float4 soft = scattered.SampleLevel(edge, uv, 0);
    float2 gone = (uv - lamp.xy * view.z / view.xy) * float2(view.w, 1.);
    float spread = exp(-dot(gone, gone) * 2.1);
    // None of it lies in front of the body that hides the lamp.
    spread *= saturate(.93 + 8. * far);
#ifdef VOID
    if (hole(here)) spread *= .5 * smoothstep(-.1, 2.6, far / here.z);
#endif
    c += palB[2].rgb * soft.a * soft.a * spread * .034 * (.35 + .65 * base.a) * clock.w * (DAWN > 0. ? 1. : 1. - GONE);
    // Dust of ice at two distances. It shows where light falls on it: beside the
    // lamp, around the hand, and along the front of a new scene.
    float2 e = (p - pointer.xy * view.xy) / view.z;
    float hand = prior.z * exp(-dot(e, e) / 22500.);
    float air = luma(soft.rgb);
    float show = max(max(hand * .85, turn.y), smoothstep(.006, .080, air) * .60) * smoothstep(0., .010, far);
    [branch] if (show > .01) {
#ifdef VOID
        if (hole(here)) p = lerp(p, pulled(uv, here) * view.xy, turn.x);
#endif
        float2 w = p / view.z + map.SampleLevel(edge, uv, 0).xy * view.xy / view.z;
        float dust = motes(w + lean * 14. - float2(blow.x * .55, -clock.x * 1.9), 54., 3.) * .55
            + motes(w + lean * 40. - float2(blow.x * 1.05, -clock.x * 3.7), 83., 57.);
        c += dust * show * (.055 + 1.3 * air) * (DAWN > 0. ? 1. : 1. - GONE);
    }
    return float4(finish(c, q), 1.);
}
float sdf(float2 q, float2 half2, float r) {
    float2 a = abs(q) - half2 + r;
    return length(max(a, 0.)) + min(max(a.x, a.y), 0.) - r;
}
// The light that travels along the rim. It goes to the hand and waits there.
// xyz: its colour at this point, w: its power.
float4 beam(float2 p) {
    float s = view.z;
    float2 e = (p - halo.xy) / s;
    float r = length(e), l = halo.w;
    float side = clamp(dot(e, way.xy) / (r * .34 + 6.), -1., 1.);
    float power = halo.z * (exp(-r * r / (l * l)) + .30 * exp(-r / (l * 1.9)));
    // Nobody near, hardly any colour: it is the answer to the hand.
    return float4(lerp(1., prism(side * r / (l * 2.7)), .30 + .70 * halo.z), power);
}
// What is written on a panel, or the digits: see `glyph`.
Texture2D<float4> mask : register(t5);
// A panel on its way. It is a body of smoke then, not a shape that is cut: the
// wind brings it from below and it gathers, or the wind takes it along, rolls it
// up and thins it out. Every point asks where its smoke belongs in the finished
// panel. `way.w` is another number each time, so no two are alike.
// `home`: that place, in desktop pixels. `keep`: what is left of the ink there.
float4 waft(float2 p, float2 at, out float2 home, out float keep) {
    float s = view.z, m = 1. - look.y, seed = place.z + way.w;
    // Its sign is the side the wind blew to when this began.
    bool gone = abs(place.w) > 1.5;
    float2 half2 = box.zw / s, q = (p - box.xy) / s;
    // Small things do not have the room for large eddies.
    float big = saturate(min(half2.x, half2.y) / 90.), k = smoothstep(0., .78, m);
    float lean = frac(seed * .731) - .5, side = place.w < 0. ? -1. : 1.;
    float2 dir = gone ? float2(side * (.95 + .5 * lean), -.62 + .7 * lean) : float2(-side * (.45 + lean), .95);
    float t = clock.x * .30 + seed * 1.7;

    float2 x = q - dir * (12. + 92. * big) * m * sqrt(m);
    // One slow roll around a point that is never the same.
    float2 eye = half2 * float2(lean * 1.3, frac(seed * .417) - .5);
    float2 r = x - eye;
    float far = dot(r, r) / (dot(half2, half2) * .42 + 1.);
    float turn = (frac(seed * .293) > .5 ? 1. : -1.) * k * 2.1 * exp(-far);
    float sn, cs;
    sincos(turn, sn, cs);
    x = eye + float2(r.x * cs - r.y * sn, r.x * sn + r.y * cs);
    // The large eddies carry the small ones, which is what makes them curl.
    x -= swirl(x * .0072 + seed, t) * 118. * k * big;
    x -= swirl(x * .0170 + seed * 1.3, t * 1.5) * 50. * k * lerp(.30, 1., big);
    x -= swirl(x * .0430 - seed, t * 2.2) * 17. * k * lerp(.45, 1., big);

    home = box.xy + x * s;
    keep = 0.;
    // Where the air folds, much of the panel is pressed into a few pixels. What is
    // fine there would only flicker in steps, so it goes soft instead.
    float press = max(length(ddx(x)), length(ddy(x))) * s;
    float fine = saturate(1.75 - press * .25);
    float a = noise3(float3(x * .0150, t * .8));
    // The outline is the first thing to go, unevenly, and its corners before it.
    float round_ = lerp(look.x / s, min(half2.x, half2.y), smoothstep(.10, .46, m) * .92);
    float edge_ = (sdf(x, half2, round_) + (a + .25) * 170. * big * k) / (3. + (10. + 58. * big) * m);
    float cover_ = 1. - smoothstep(-1., .35, edge_);
    [branch] if (cover_ < .004) return 0.;
    float b = noise3(float3(mul(TURN, x) * .0390 + a * 1.5, t * 1.2));
    float c = noise3(float3(mul(TURN, mul(TURN, x)) * .0980 + b * 1.6, t * 1.9));
    // Words go first and come last. Nobody should read half of one in the smoke.
    float2 moved = (x - q) / 30.;
    // The holes in them close with the body. One that is still open when the smoke
    // hands over would shut in a single frame, and all of the panel would flash.
    keep = saturate((look.y - .64 + (.30 * b + .16 * a) * saturate(m * 3.4)) / .20) * cover_ * exp(-dot(moved, moved)) * fine;
    float f = .5 + a * .95 + b * .62 + c * .34;
    // The side that meets the wind goes first, and comes last.
    f += dot(x / max(half2, 1.), dir) * .42 * smoothstep(0., .3, m);
    // Nothing is left where the room for it ends.
    float room = min(min(at.x - quad.x, at.y - quad.y), min(quad.x + quad.z - at.x, quad.y + quad.w - at.y));
    room = min(room, min(min(at.x, at.y), min(origin.z - at.x, origin.w - at.y))) / s;
    float d = cover_ * smoothstep(0., 1., room / 52. - .5 * saturate(b + .3));
    // The strip stays in sight while a panel rises from it.
    d *= 1. - .85 * big * big * smoothstep(-64., -48., (p.y - view.y) / s);
    float m2 = m * m;
    d *= smoothstep(0., 1., (f - m * 1.12 - m2 * m2 * .5 + .50) / .62) * smoothstep(0., .24, look.y);
    [branch] if (d < .003) return 0.;

    // Lit from above like the bank it came from: folds in shade, edges alight,
    // and threads where the air has drawn it out.
    float2 up = mul(float2x2(cs, sn, -sn, cs), float2(-5., -15.));
    float lit_ = a - noise3(float3((x + up) * .0150, t * .8));
    float e = noise3(float3(x * float2(.030, .052) + a * 2.6, t * 1.4 + 5.));
    float strand = exp(-abs(e) * 15.) * smoothstep(.10, .45, m);
    float sun = saturate(.34 + 1.6 * lit_ + .60 * b + .34 * c);
    float line_ = d * (1. - d) * 4.;
    float smoke = lerp(.008, .46, saturate(sun * sun * 1.15 + (.36 * line_ * sun + .30 * strand) * fine));
    float3 around = scattered.SampleLevel(edge, p / view.xy, 0).rgb;
    float3 col = palB[3].rgb * lerp(.004, smoke, smoothstep(.02, .50, m)) + around * .55 * m;
    float alpha = d * lerp(.97, .60, smoothstep(.15, .95, m));
    return float4(sqrt(col) * alpha, alpha);
}
// The place the hand is on inside of a panel. It is light in the glass, not
// another body: it adds to what is there, stands still and only fades.
float4 gleam(float2 p) {
    float s = view.z;
    float2 q = p - box.xy;
    float d = sdf(q, box.zw, look.x);
    [branch] if (d > 1.) return 0.;
    float inside = saturate(.5 - d), v = q.y / box.w * .5 + .5;
    float4 light = beam(p);
    float2 e = (p - pointer.xy * view.xy) / s;
    float hand = prior.z * exp(-dot(e, e) / 5200.);
    float3 white = palB[3].rgb;
    float3 c = white * (.0070 + .0075 * (1. - v) + .020 * hand);
    float hair = exp(-pow((d + .8 * s) / (.62 * s), 2.));
    float core = exp(-pow((d + .9 * s) / (1.15 * s), 2.));
    c += white * hair * (.030 + .050 * (1. - v)) + lerp(light.rgb, 1., .35) * light.w * core * .95;
    c += light.rgb * light.w * .07 * exp(d / (5. * s));
    return float4(sqrt(c), 0.) * inside * look.y;
}
// The panel material: black ice. Everything that is not smoke is night. There is
// smoke in it at two depths, and the edge is thick enough to bend the room.
float4 condense(float4 pos : SV_Position) : SV_Target {
    float s = view.z, t = clock.x;
    float2 p = pos.xy - origin.xy + place.xy;
    [branch] if (place.w == 0.) return gleam(p);
    float2 q = p - box.xy;
    // On its way it is smoke. Only the last of it settles into a panel.
    float4 loose_ = 0., ink = 0.;
    float mix_ = smoothstep(0., .15, 1. - look.y);
    [branch] if (mix_ > 0.) {
        float2 home;
        float keep;
        loose_ = waft(p, pos.xy - origin.xy, home, keep);
        // What is written on it goes the same way as the smoke it is written on.
        [branch] if (way.z > 0. && keep > 0.) {
            float2 at = (home - note.xy) / note.zw;
            if (all(at > 0.) && all(at < 1.)) ink = mask.SampleLevel(edge, at, 0) * keep;
        }
        [branch] if (mix_ >= 1.) return loose_ * (1. - ink.a) + ink;
    }
    float d = sdf(q, box.zw, look.x);
    [branch] if (d > 28. * s) return loose_ * mix_ * (1. - ink.a) + ink;
    float reveal = look.y, heat = look.z, dense = look.w;
    float2 uv = p / view.xy;

    float depth = saturate(-d / (13. * s));
    float2 arc = abs(q) - box.zw + look.x;
    float2 normal = max(arc.x, arc.y) > 0. ? max(arc, 0.) : (arc.x > arc.y ? float2(1., 0.) : float2(0., 1.));
    normal *= sign(q) / max(length(normal), 1e-4);

    // The far side of a thin pill is close by, but it faces the other way.
    float4 light = 0.;
    float3 around = 0.;
    float facing = 0.;
    [branch] if (d > -46. * s) {
        light = beam(p);
        facing = dot(normal, float2(way.y, -way.x));
        light.w *= lerp(.30, 1., saturate(.5 + .9 * facing));
        around = scattered.SampleLevel(edge, uv + normal * 16. * s / view.xy, 0).rgb;
    }

    float3 white = palB[3].rgb;
    float3 c = 0.;
    // The threads of the room go on inside, further back and closer to the eye.
    // They move against each other with the hand, which is what depth is.
    float2 lean = clamp((pointer.xy * view.xy - box.xy) / (box.zw + 60. * s), -1., 1.) * prior.z;
    float4 back = soften(silks, uv + (lean * 7. - normal * (1. - depth) * 5.) * s / view.xy, SILK);
    float swell = back.z - .5;
    // Three states of the same body. Solid ice has an edge, mist has a soft one, and
    // smoke has none: the folds that drift by decide where it ends.
#ifdef AIRY
    float airy = saturate(1. - dense / .60);
    float torn = d + airy * s * (1.5 - 20. * swell - 5. * back.y);
    float inside = saturate(.5 - torn / (1. + 11. * airy * s));
    inside = lerp(inside, inside * inside * (3. - 2. * inside), airy);
#else
    static const float airy = 0.;
    float inside = saturate(.5 - d);
#endif
    [branch] if (inside > 0.) {
        float lens = (1. - depth) * (1. - depth) * (1. - .85 * airy);
        // What lies behind is felt in the middle, and bent at the thick edge.
        float2 bend = normal * lens * -20. * s / view.xy;
        c = scattered.SampleLevel(edge, uv + bend, 0).rgb * lerp(.085, .016, dense);
        float3 room = lit.SampleLevel(edge, uv - normal * lens * lens * 34. * s / view.xy, 0).rgb;
        c += room * lens * lerp(.26, .13, dense);
        float v = q.y / box.w * .5 + .5;
        c += white * (.0010 + .0016 * (1. - v) + .004 * heat);

        float2 front_ = uv + (lean * -13. - normal * (1. - depth) * 11.) * s / view.xy;
        float near = soften(silks, front_, SILK).y;
        // Deep inside of a large panel things are written, so the smoke thins out.
        float deep = max(-d / s - 30., 0.);
        float quiet = lerp(.26, 1., exp(-deep / 34.));
        float4 there = beam(p);
        float2 e = (p - pointer.xy * view.xy) / s;
        float hand = prior.z * exp(-dot(e, e) / 9000.);
        float shine_ = pow(max(there.w, 0.), .7);
        float threads = back.x * saturate(.62 + 1.6 * swell);
        // Light goes through smoke, and ice keeps it.
        c += airy * (around * .30 + white * (.004 + .030 * saturate(.35 + 1.8 * swell)));
        c += lerp(there.rgb, 1., .45) * (1. + 1.4 * airy) * (threads * (.011 + .115 * shine_ + .022 * hand)
            + near * near * (.007 + .150 * shine_ + .034 * hand)) * quiet * depth;

        // Light that enters through the rim, and what comes back from the other
        // side of the glass.
        // Smoke has no rim: the same light goes in deep and is lost there.
        c += light.rgb * light.w * lerp(.20 * exp(d / (2.6 * s)) + .035 * exp(d / (10. * s)),
            .075 * exp(-pow((d + 12. * s) / (13. * s), 2.)), airy);
        float echo = exp(-pow((d + 4.2 * s) / (1.1 * s), 2.));
        c += white * echo * (.010 + .050 * halo.z * saturate(-facing)) * saturate(box.w / s * .06) * (1. - airy);
        // White text must keep at least 7:1 on every pixel, whatever drifts by.
        float l = luma(c), cap = .078 + .022 * heat + .8 * (1. - depth) * light.w;
        c *= cap / (cap + max(0., l - cap * .45));

        // The contour: a hair of light all around, white heat under the hand.
        float top = saturate(.55 - .62 * normal.y - .18 * normal.x);
        float hair = exp(-pow((d + .8 * s) / (.62 * s), 2.));
        float core = exp(-pow((d + .9 * s) / (1.15 * s), 2.));
        c += (white * (.018 + .045 * top) + around * (.10 + .30 * top)) * hair * reveal * (1. - airy);
        c += lerp(light.rgb, 1., saturate(light.w * 1.5 - .62)) * light.w * core * 1.55 * reveal * (1. - airy);
    }

    // Outside: contact shade, a breath of loose vapour, and the bloom.
    float2 sq = q - float2(0., 4.5 * s);
    float far = max(d, 0.) / s;
    float shade = .50 * dense * reveal * exp(-max(sdf(sq, box.zw, look.x), 0.) / (9. * s));
    float loose = saturate(.10 + swell * .9 + back.y * .5) * exp(-far / (6.5 + 9. * heat));
    float mist = loose * reveal * (.16 + .3 * heat) * .5;
    float3 cloud = sqrt(white * .05 + around * 1.15);
    float3 bloom = sqrt(lerp(light.rgb, 1., saturate(light.w * 1.3 - .7) * exp(-far / 3.))
        * light.w * reveal * (.85 * exp(-far / 1.7) + .16 * exp(-far / 5.5)) * (1. - .92 * airy));
    // Hide everything before the quad ends.
    float fade = saturate((28. * s - d) / (12. * s));
    float a = 1. - (1. - shade) * (1. - mist);
    float3 outside = (cloud * mist * (1. - luma(bloom)) + bloom) * fade;
    a = 1. - (1. - a * fade) * (1. - luma(bloom) * fade * .85);
    float4 all_ = lerp(float4(lerp(outside, finish(c, p), inside), lerp(a, 1., inside)), loose_, mix_);
    return all_ * (1. - ink.a) + ink;
}
// What is written on a small panel, which may move under it. Nothing of it is
// ever seen outside of the panel. `look`: radius, strength, soft edge at the sides.
float4 letters(float4 pos : SV_Position) : SV_Target {
    float2 p = pos.xy - origin.xy + place.xy;
    float2 at = (p - note.xy) / note.zw;
    float d = sdf(p - box.xy, box.zw, look.x);
    [branch] if (d > .5 || any(at < 0.) || any(at > 1.)) return 0.;
    float ends = saturate((box.z - abs(p.x - box.x)) / look.z);
    return mask.SampleLevel(edge, at, 0) * look.y * saturate(.5 - d) * ends;
}
// Digits. r: previous, g: current, b and a: the same after a wide blur.
float4 glyph(float4 pos : SV_Position) : SV_Target {
    float s = view.z, t = clock.x, k = place.w;
    float2 p = pos.xy - origin.xy + place.xy;
    float2 corner = box.xy - box.zw, size = box.zw * 2.;
    float2 world = p / s;
    float2 drift = map.SampleLevel(edge, p / view.xy, 0).xy * view.xy / s;
    float2 w0 = mul(TURN, world + drift * .6) * .017;
    // Below them stands the date, so a wind from above takes them only a little way.
    float2 slide = drift * .25;
    slide.y /= 1. + max(-slide.y, 0.) / 7.;
    float n = noise3(float3(w0 + float2(-.06, .11) * t, t * .09));
    float2 w1 = mul(TURN, w0) * 2.6 + n * 2.;
    float n2 = noise3(float3(w1 + float2(-.09, .22) * t, t * .14));
    float n3 = noise3(float3(mul(TURN, w1) * 2.5 + n2 * 2.1 + float2(0., .4) * t, t * .2));
    float smoke = .5 + n * .75 + n2 * .55 + n3 * .2;
    float2 push = float2(n2 + .5 * n3, n + .4 * n3);

    // The old minute leaves upwards. The new one gathers from below.
    float gone = k, come = smoothstep(.0, 1., k);
    float2 up = float2(0., 1.) * s;
    float2 u0 = (p - corner + slide * s + (push * 46. * s + up * 30.) * gone * gone) / size;
    float2 u1 = (p - corner + slide * s + (push * 34. * s - up * 16.) * (1. - come) * (1. - come)) / size;
    float4 a = mask.SampleLevel(edge, u0, 0), b = mask.SampleLevel(edge, u1, 0);
    float old = lerp(a.r, a.b, saturate(gone * 2.)) * saturate(1.15 - gone * 1.6 - (smoke - .5) * gone * 2.);
    float fresh = lerp(b.a, b.g, saturate(come * 1.6 - .6)) * saturate(come * 1.7 - (1. - smoke) * (1. - come) * 1.4);
    // Leaving and arriving as a whole, the digits thin out along the smoke.
    float whole = saturate((look.y * 1.9 - smoke * .9) * 1.8);
    float ink = saturate(k >= 1. ? b.g : max(old, fresh)) * whole;

    // Steam: the blurred digits, carried up by the same noise.
    float2 rise = (p - corner + float2(push.x * 26. - blow.y * .42, 13. + 30. * (smoke - .2)) * s) / size;
    float4 h = mask.SampleLevel(edge, rise, 0);
    float steam = lerp(h.b, h.a, k) * saturate(smoke * 1.5 - .42) * look.y;
    float3 accent = palB[3].rgb;
    float3 behind = scattered.SampleLevel(edge, p / view.xy, 0).rgb;

    // Lit from above, translucent below, dense enough to read at a glance.
    float v = saturate((p.y - corner.y) / size.y);
    float body = .80 + .30 * (smoke - .5) - .20 * v * v;
    float3 c = lerp(1., accent * 1.25, .16 + .34 * v) * body + behind * .3;
    float3 glow = sqrt(accent) * steam * .34;
    return float4(lerp(glow, finish(saturate(c), p), ink), lerp(steam * .20, 1., ink * .96));
}

// -------------------------------------------------------------- flights --
// Windows that leave as smoke, see flight.rs. What they show is torn off in shreds,
// and a shred is dye in the air from then on. Nothing is moved, scaled or cut.
// origin.zw: size of the target. note: the part of the desktop it stands for.
// way: the mouth in the strip, how hard it draws or pushes, seconds.
// quad, box, halo: where smoke is sent to when it pushes, two places in each.
Texture2D<float4> dye : register(t2);
RWTexture2D<float4> dyeOut : register(u0);
Texture2D<float4> shreds : register(t1);
// The air between the windows and the strip, in units of the layout per second.
float2 draught(float2 p, float2 mouth, float pull, float seed) {
    float t = clock.x, hard = abs(pull);
    float2 to = mouth - p;
    float far = length(to), close_ = exp(-far / 240.);
    // Still at the very mouth, or the air would jump over it.
    to /= max(far, 1.) + 900. / (far + 12.);
    float2 v = swirl(p * .0036 + seed, t * .5) * 520. + swirl(p * .0098 - seed, t * .9) * 300.
        + swirl(p * .0250 + seed, t * 1.7) * 120.;
    v *= 1. - .45 * hard;
    // It turns as it goes in, like everything that goes down a drain.
    [branch] if (pull >= 0.) v += to * pull * (560. + 980. * close_);
    v += float2(-to.y, to.x) * hard * 520. * close_;
    v.y -= 84. * (1. - hard);
    return v;
}
// A thread of smoke for every place where a window is about to be.
float2 jets(float2 p, float2 mouth) {
    float4 rows[3] = { quad, box, halo };
    float2 v = 0.;
    float sum = 0.;
    p += swirl(p * .0060, clock.x * .8) * 46.;
    [unroll] for (int i = 0; i < 6; i++) {
        float2 there = i & 1 ? rows[i / 2].zw : rows[i / 2].xy, to = there / view.z - mouth;
        float far = max(length(to), 1.);
        to /= far;
        float2 q = p - mouth;
        float along = dot(q, to), wide = 26. + .20 * max(along, 0.);
        float aside = dot(q, float2(-to.y, to.x)) / wide;
        // Thrown up fast, it slows down where it is to stay.
        float k = exp(-aside * aside) * smoothstep(-60., 20., along) * smoothstep(far + 130., far - 190., along);
        k *= any(there);
        v += to * k * (1050. + 1.7 * far);
        sum += k;
    }
    return v / max(sum, 1.);
}
// way.zw as above. look: how fast it thins out, how hard the mouth gushes.
[numthreads(8, 8, 1)]
void drift(uint3 id : SV_DispatchThreadID) {
    float2 uv = (id.xy + .5) / origin.zw;
    float s = view.z, dt = way.w;
    float2 p = (note.xy + uv * note.zw) / s, mouth = way.xy / s;
    float2 v = draught(p, mouth, way.z, place.z);
    // Half a step back, so that turning air turns and does not throw things outwards.
    v = draught(p - v * dt * .5, mouth, way.z, place.z);
    [branch] if (way.z < 0.) v += jets(p, mouth) * -way.z;
    v += velocity.SampleLevel(edge, p * s / view.xy, 0) / FLOW * view.xy / s * .8;
    float2 from = uv - v * dt * s / note.zw;
    float4 d = dye.SampleLevel(edge, from, 0);
    float2 rim = saturate(min(from, 1. - from) * 40.);
    d *= rim.x * rim.y;
    // What had a colour becomes ash. Black ash would be a hole in the night.
    float3 ash = luma(d.rgb) * .62 + d.a * .19;
    d.rgb = lerp(ash, d.rgb, exp(-dt * 4.2));
    float far = length(mouth - p);
    d *= exp(-dt * look.x) * lerp(1., smoothstep(2., 54., far), saturate(way.z));
    [branch] if (look.y > .001) {
        float n = saturate(.55 + 1.5 * noise3(float3(p * .030, clock.x * 2.6 + place.z)));
        float k = saturate(look.y * exp(-far * far / 2600.) * n * dt * 34.);
        d = lerp(d, float4(.64, .64, .64, 1.) * .94, k);
    }
    dyeOut[id.xy] = d;
}
// How much of a window is still a window there. It goes in shreds, first where the
// air takes hold of it.
float whole_(float2 p, float torn, float2 ramp) {
    float s = view.z;
    float2 q = (p - box.xy) / s, half_ = max(box.zw / s, 1.), to = way.xy / s - box.xy / s;
    to /= max(length(to), 1.);
    q += swirl(q * .009 + place.z, place.z) * 34.;
    float n = noise3(float3(q * .0085, place.z)) + .55 * noise3(float3(mul(TURN, q) * .021, place.z + 3.))
        + .30 * noise3(float3(q * .056, place.z + 9.)) + .14 * noise3(float3(q * .15, place.z + 17.));
    // What gathers does so where its smoke arrives.
    float side = dot(q / half_, to) * (1. - 2. * place.w);
    return smoothstep(ramp.x, ramp.y, n * .62 - side * .26 + .92 - torn * 1.86);
}
// What it shows. A place where a window is about to be is black ice with its icon.
float4 face_(float2 p) {
    float2 q = p - box.xy;
    [branch] if (place.x < .5) return mask.SampleLevel(edge, q / (2. * box.zw) + .5, 0);
    float s = view.z, d = sdf(q, box.zw, 9. * s);
    float inside = saturate(.5 - d);
    [branch] if (inside <= 0.) return 0.;
    float top = saturate(.5 - q.y / (2. * box.w));
    float cloud = noise3(float3(p / s * .012, clock.x * .16)) + .5 * noise3(float3(p / s * .034, clock.x * .27));
    float c = .030 + .034 * top + .050 * saturate(cloud + .28);
    c += exp(d / (1.1 * s)) * (.10 + .46 * top * saturate(.5 + .5 * sin(p.x / s * .006 + clock.x * .7)));
    float4 body = float4(c, c, c, 1.) * inside * float4(1., 1., 1., .965);
#ifdef VEIL
    // The hand carries a light. Ice takes it apart at the edges near it, and the block
    // that is meant is lit from within.
    float2 off = (p - way.zw) / s;
    float near_ = exp(-dot(off, off) / 90000.), lit_ = look.x;
    float along = abs(q.x) * box.w > abs(q.y) * box.z ? off.y : off.x;
    float rim = exp(d / (1.5 * s)) * (near_ * (.34 + .95 * lit_) + .22 * lit_);
    float halo_ = exp(d / (30. * s)) * (.05 + .24 * near_) * lit_;
    // Smoked glass: what rolls below is seen in the middle of it, darker towards the edge.
    float clear_ = saturate(1. - exp(d / (64. * s))) * (.50 + .28 * lit_);
    c = .012 + .020 * top + exp(d / (1.1 * s)) * (.09 + .30 * top);
    body = float4(c, c, c, 1. - clear_) * inside;
    body.rgb += inside * (rim * prism(clamp(along / 300., -1., 1.)) + halo_ + lit_ * .030);
#endif
    [branch] if (place.y > .5) {
        float2 at = q / (56. * s) + .5;
        if (all(at > 0.) && all(at < 1.)) {
            float4 icon = mask.SampleLevel(edge, at, 0);
            body = body * (1. - icon.a) + icon;
        }
    }
    return body;
}
float4 shed(float4 pos : SV_Position) : SV_Target {
    float2 p = note.xy + (pos.xy - origin.xy) / origin.zw * note.zw;
    float2 q = abs(p - box.xy);
    [branch] if (any(q > box.zw)) return 0.;
    // Wider than the edge that is seen, so that one frame flows into the next.
    float2 ramp = float2(-.09, .26);
    float k = saturate(whole_(p, look.y, ramp) - whole_(p, look.z, ramp));
    [branch] if (k < .002) return 0.;
    float2 e = note.zw / origin.zw * .8;
    return k * .25 * (face_(p + e) + face_(p - e) + face_(p + float2(e.x, -e.y)) + face_(p + float2(-e.x, e.y)));
}
#ifdef VEIL
// Cold smoke wells up out of the strip and covers the screen while windows change their
// places in it. look.x: how far it has come. halo.x: the floor. way: where it comes
// from, and the hand.
float4 shroud(float2 p) {
    float s = view.z, t = clock.x, high = note.w / s;
    // The window in the hand stirs this smoke as well.
    float2 w = p - wind.SampleLevel(edge, p * s / view.xy, 0) / FLOW * view.xy / s * .26;
    w += swirl(w * .0031 + 5., t * .15) * 130.;
    w += swirl(w * .0100, t * .32) * 38.;
    float a = noise3(float3(w * .0040, t * .10));
    float b = noise3(float3(mul(TURN, w) * .0098 + a * .9, t * .22));
    float c = noise3(float3(w * float2(.0120, .0360) + b * 1.7, t * .38));
    float e = noise3(float3(mul(TURN, w) * .0410 + c, t * .60));
    float n = a + .60 * b + .30 * c + .12 * e;
    float up = (halo.x / s - p.y) / high, side = (p.x - way.x / s) / high;
    float front = look.x * 1.80 - max(up, 0.) - side * side * .55 * (1. - look.x) + n * .62 - .34;
    [branch] if (front <= 0.) return 0.;
    float body = smoothstep(0., .17, front);
    // The strip stays in sight, as if it lay on the floor of it.
    body *= smoothstep(-.012, .010, up);
    // Lit from above, in folds, and brighter where it is thin.
    float sun = saturate(.40 + 1.05 * a + .85 * b + .50 * c + .22 * e);
    float strand = exp(-abs(c + .4 * e) * 17.) * saturate(.6 + 1.2 * b);
    float col = .034 + .300 * sun * sun + .130 * strand * sun + .075 * exp(-max(up, 0.) * 5.) * (.5 + n);
    col += .30 * exp(-front * front * 70.) * saturate(.55 + n);
    float2 off = p - way.zw / s;
    col += .10 * exp(-dot(off, off) / 62000.) * (.6 + n);
    return float4(saturate(col).xxx * body, body) * float4(1., 1., 1., .985);
}
#endif
float4 plume(float4 pos : SV_Position) : SV_Target {
    float2 uv = (pos.xy - origin.xy) / origin.zw;
    float4 d = soften(shreds, uv, place.xy);
    float s = view.z, t = clock.x;
    float2 p = (note.xy + uv * note.zw) / s;
#ifdef VEIL
    float4 under = shroud(p);
#else
    float4 under = 0.;
#endif
    [branch] if (d.a < .004) return under;
    float2 w = p + swirl(p * .011, t * .6) * 30.;
    float a = noise3(float3(w * .019, t * .7)), b = noise3(float3(mul(TURN, w) * .047 + a, t * 1.2));
    float c = noise3(float3(w * float2(.030, .085) + b * 1.4, t * 1.6));
    // Lit from above, like all the smoke in the room.
    float over = shreds.SampleLevel(edge, uv + float2(-6., -16.) * s / note.zw, 0).a;
    float sun = saturate(.40 + 1.5 * (d.a - over) + .55 * a + .35 * b);
    float strand = exp(-abs(c) * 15.) * saturate(1.3 - d.a);
    // Where it is thin it is torn, not pale.
    float n = a + .6 * b + .35 * c;
    float body = saturate(d.a * 1.25) * lerp(saturate(.62 + 1.9 * n), 1., smoothstep(.45, 1., d.a));
    float3 col = d.rgb / d.a * (.50 + .85 * sun) + (.05 + .26 * strand) * sun;
    body *= .95;
    return float4(saturate(col) * body, body) + under * (1. - body);
}
float4 ghost(float4 pos : SV_Position) : SV_Target {
    float2 p = note.xy + (pos.xy - origin.xy) / origin.zw * note.zw;
    float2 q = abs(p - box.xy);
    [branch] if (any(q > box.zw)) return 0.;
    float k = whole_(p, look.z, float2(0., .13));
    [branch] if (k < .004) return 0.;
    float4 c = face_(p);
    // Light comes through where it has become thin.
    c.rgb = min(c.rgb + k * (1. - k) * 1.1 * c.a, c.a);
    return c * k;
}

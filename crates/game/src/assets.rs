//! Loading the art: only the frames the game uses, cut to their painted area, anchored at the feet,
//! and recoloured into a handful of palettes per body so that people can be told apart.

use contract::BodyType;
use macroquad::miniquad::{BlendFactor, BlendState, BlendValue, Equation};
use macroquad::prelude::*;

const ROOT: &str = "assets/quiver";

/// One drawable frame. `ax`, `ay` is where the feet stand, in the frame's own pixels.
pub struct Frame {
    pub tex: Texture2D,
    pub w: f32,
    pub h: f32,
    pub ax: f32,
    pub ay: f32,
}

/// The groups of frames a body may have. Missing ones are faked in code by the pose drawing.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum Slot {
    Idle,
    Ease,
    Walk,
    Light,
    Heavy,
    Jump,
    Air,
    Hurt,
    Ko,
    Crouch,
    Rest,
}
const N_SLOTS: usize = 11;

/// How a group of frames finds its feet.
#[derive(Copy, Clone)]
enum Anchor {
    /// Looping cycles: one anchor for the whole group (the average foot position), so the body does not jitter.
    Mean,
    /// One-shot moves on a shared canvas: anchored where the first frame stands, keeping the drawn lunge.
    First,
    /// Each frame under its own feet.
    Feet,
    /// Each frame under the middle of its painted area (lying, kneeling, airborne).
    Own,
}

struct Group {
    slot: Slot,
    dir: &'static str,
    files: &'static [&'static str],
    anchor: Anchor,
}

const fn g(slot: Slot, dir: &'static str, files: &'static [&'static str], anchor: Anchor) -> Group {
    Group { slot, dir, files, anchor }
}

const CHAD: &str = "characters/playable/chad/resources/sprites";
const SARGENT: &str = "characters/enemies/sargent/resources/sprites";
const TAXMAN: &str = "characters/enemies/tax_man/resources/sprites";

const LIGHT_GROUPS: [Group; 10] = [
    g(Slot::Idle, "idle", &["idle_00", "idle_01", "idle_02", "idle_03"], Anchor::Mean),
    g(Slot::Ease, "turn_around", &["turnaround_01"], Anchor::Own),
    g(
        Slot::Walk,
        "walk",
        &["walk_00", "walk_01", "walk_02", "walk_03", "walk_04", "walk_05", "walk_06", "walk_07", "walk_08", "walk_09", "walk_10", "walk_11"],
        Anchor::Mean,
    ),
    g(Slot::Light, "punches", &["punch1_00", "punch1_01", "punch2_00", "punch2_01"], Anchor::Feet),
    g(Slot::Heavy, "punches", &["punch3_00", "punch3_01", "punch3_02", "punch3_04"], Anchor::First),
    g(Slot::Jump, "jump", &["jump_01", "jump_02", "jump_03", "jump_04"], Anchor::Own),
    g(Slot::Air, "air_attack", &["air_attack_00", "air_attack_01"], Anchor::Own),
    g(Slot::Hurt, "hurt", &["hurt_high", "hurt_mid"], Anchor::Feet),
    g(Slot::Ko, "knock_out", &["knockout_00", "knockout_01", "knockout_02", "knockout_03", "knockout_04", "knockout_05"], Anchor::Own),
    g(Slot::Crouch, "punches", &["punch3_00"], Anchor::Feet),
];

const MEDIUM_GROUPS: [Group; 10] = [
    g(Slot::Idle, "idle", &["idle_00", "idle_01", "idle_02", "idle_03"], Anchor::Mean),
    g(Slot::Ease, "turn_around", &["turnaround_01"], Anchor::Own),
    g(
        Slot::Walk,
        "walk",
        &["walk_00", "walk_01", "walk_02", "walk_03", "walk_04", "walk_05", "walk_06", "walk_07", "walk_08", "walk_09", "walk_10", "walk_11"],
        Anchor::Mean,
    ),
    g(Slot::Light, "attacks/punch_1", &["punch_1_00", "punch_1_01", "punch_1_02", "punch_1_03"], Anchor::First),
    g(
        Slot::Heavy,
        "attacks/punch_2",
        &["punch_2_01", "punch_2_02", "punch_2_03", "punch_2_04", "punch_2_05", "punch_2_06", "punch_2_07", "punch_2_08", "punch_2_09"],
        Anchor::First,
    ),
    g(Slot::Jump, "jump", &["jump_03", "jump_05", "jump_06", "jump_07"], Anchor::Own),
    g(Slot::Air, "jump", &["jump_04"], Anchor::Own),
    g(Slot::Hurt, "hurt", &["injured_00", "injured_01"], Anchor::Feet),
    g(Slot::Ko, "knockout", &["ko_00", "ko_01", "ko_02", "ko_03", "ko_04", "ko_05"], Anchor::Own),
    g(Slot::Crouch, "jump", &["jump_02"], Anchor::Feet),
];

const HEAVY_GROUPS: [Group; 8] = [
    g(Slot::Idle, "idle", &["idle_00", "idle_01", "idle_02", "idle_03", "idle_04", "idle_05", "idle_06", "idle_07"], Anchor::Mean),
    g(Slot::Ease, "turn", &["turnaround_01"], Anchor::Own),
    g(
        Slot::Walk,
        "walk",
        &[
            "walk_00", "walk_01", "walk_02", "walk_03", "walk_04", "walk_05", "walk_06", "walk_07", "walk_08", "walk_09", "walk_10", "walk_11",
            "walk_12", "walk_13", "walk_14", "walk_15",
        ],
        Anchor::Mean,
    ),
    g(Slot::Light, "attacks/slap", &["slap_2_01", "slap_2_02", "slap_2_04", "slap_2_05"], Anchor::First),
    g(
        Slot::Heavy,
        "attacks/combo_sequence",
        &[
            "attack_00", "attack_01", "attack_02", "attack_03", "attack_04", "attack_05", "attack_06", "attack_07", "attack_08", "attack_09",
            "attack_10", "attack_11", "attack_12", "attack_13", "attack_14",
        ],
        Anchor::First,
    ),
    g(Slot::Hurt, "hurt", &["injury_small", "injury_medium"], Anchor::Feet),
    g(Slot::Ko, "knockout", &["injury_knockout_impact", "knock_out"], Anchor::Own),
    g(Slot::Rest, "seated/laughing", &["laughter_00", "laughter_01", "laughter_02", "laughter_03"], Anchor::Own),
];

/// Which colours of a body are its clothes, and what each palette does to them.
struct Dye {
    /// Hue window in degrees (may wrap past 360) and the saturation range that counts as cloth.
    hue: (f32, f32),
    sat: (f32, f32),
    /// Dull cloth needs more colour before a new hue shows.
    sat_gain: f32,
    /// Hue shift per palette, in degrees. Palette 0 is always the original.
    shifts: &'static [f32],
}

const LIGHT_DYE: Dye = Dye { hue: (185.0, 255.0), sat: (0.10, 1.0), sat_gain: 1.0, shifts: &[0.0, 135.0, -95.0, 65.0, -170.0] };
const MEDIUM_DYE: Dye = Dye { hue: (14.0, 62.0), sat: (0.10, 0.56), sat_gain: 1.7, shifts: &[0.0, 180.0, 85.0, 265.0, -40.0] };
const HEAVY_DYE: Dye = Dye { hue: (338.0, 374.0), sat: (0.55, 1.0), sat_gain: 1.0, shifts: &[0.0, 205.0, 110.0, 275.0, 48.0] };

fn rgb_to_hsv(r: f32, g: f32, b: f32) -> (f32, f32, f32) {
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let d = max - min;
    let h = if d < 1e-5 {
        0.0
    } else if max == r {
        60.0 * ((g - b) / d).rem_euclid(6.0)
    } else if max == g {
        60.0 * ((b - r) / d + 2.0)
    } else {
        60.0 * ((r - g) / d + 4.0)
    };
    (h, if max <= 0.0 { 0.0 } else { d / max }, max)
}

fn hsv_to_rgb(h: f32, s: f32, v: f32) -> (f32, f32, f32) {
    let h = h.rem_euclid(360.0) / 60.0;
    let c = v * s;
    let x = c * (1.0 - (h % 2.0 - 1.0).abs());
    let (r, g, b) = match h as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = v - c;
    (r + m, g + m, b + m)
}

fn dye_pixels(px: &[u8], dye: &Dye, shift: f32) -> Vec<u8> {
    let mut out = px.to_vec();
    if shift == 0.0 {
        return out;
    }
    for p in out.chunks_exact_mut(4) {
        if p[3] == 0 {
            continue;
        }
        let (h, s, v) = rgb_to_hsv(p[0] as f32 / 255.0, p[1] as f32 / 255.0, p[2] as f32 / 255.0);
        let in_hue = (h >= dye.hue.0 && h <= dye.hue.1) || (h + 360.0 >= dye.hue.0 && h + 360.0 <= dye.hue.1);
        if in_hue && s >= dye.sat.0 && s <= dye.sat.1 {
            let (r, g, b) = hsv_to_rgb(h + shift, (s * dye.sat_gain).min(1.0), v);
            p[0] = (r * 255.0) as u8;
            p[1] = (g * 255.0) as u8;
            p[2] = (b * 255.0) as u8;
        }
    }
    out
}

/// A decoded image with its painted area and where its feet are.
struct Raw {
    w: usize,
    px: Vec<u8>,
    /// Painted area: x0, y0, x1, y1 (exclusive).
    bbox: (usize, usize, usize, usize),
    feet_x: f32,
}

fn decode(path: &str) -> Result<(usize, usize, Vec<u8>), String> {
    let img = image::open(path).map_err(|e| format!("cannot load {path}: {e} (run the game from the repository root, where assets/ lives)"))?;
    let img = img.into_rgba8();
    Ok((img.width() as usize, img.height() as usize, img.into_raw()))
}

fn load_raw(path: &str) -> Result<Raw, String> {
    let (w, h, px) = decode(path)?;
    let a = |x: usize, y: usize| px[(y * w + x) * 4 + 3];
    let (mut x0, mut y0, mut x1, mut y1) = (w, h, 0, 0);
    for y in 0..h {
        for x in 0..w {
            if a(x, y) > 16 {
                x0 = x0.min(x);
                y0 = y0.min(y);
                x1 = x1.max(x + 1);
                y1 = y1.max(y + 1);
            }
        }
    }
    if x1 <= x0 {
        return Err(format!("{path} is fully transparent"));
    }
    let band = ((y1 - y0) / 8).max(4).min(y1 - y0);
    let (mut sum, mut n) = (0.0f32, 0.0f32);
    for y in (y1 - band)..y1 {
        for x in x0..x1 {
            if a(x, y) > 128 {
                sum += x as f32;
                n += 1.0;
            }
        }
    }
    let feet_x = if n > 0.0 { sum / n } else { (x0 + x1) as f32 * 0.5 };
    Ok(Raw { w, px, bbox: (x0, y0, x1, y1), feet_x })
}

fn texture(w: usize, h: usize, px: &[u8]) -> Texture2D {
    let t = Texture2D::from_rgba8(w as u16, h as u16, px);
    t.set_filter(FilterMode::Linear);
    t
}

fn load_texture_file(rel: &str) -> Result<Texture2D, String> {
    let (w, h, px) = decode(&format!("{ROOT}/{rel}.png"))?;
    Ok(texture(w, h, &px))
}

/// One body type: every palette of every group of frames.
pub struct Body {
    /// Art pixels to screen pixels.
    pub scale: f32,
    /// Standing height on screen.
    pub stand: f32,
    /// [palette][slot] -> frames (empty when the art has none).
    palettes: Vec<Vec<Vec<Frame>>>,
}

impl Body {
    fn new(stand: f32, n_palettes: usize) -> Body {
        Body { scale: 1.0, stand, palettes: (0..n_palettes).map(|_| (0..N_SLOTS).map(|_| Vec::new()).collect()).collect() }
    }

    pub fn frames(&self, palette: u8, slot: Slot) -> &[Frame] {
        &self.palettes[palette as usize % self.palettes.len()][slot as usize]
    }

    fn load_group(&mut self, base: &str, group: &Group, dye: &Dye) -> Result<(), String> {
        let raws = group.files.iter().map(|f| load_raw(&format!("{ROOT}/{base}/{}/{f}.png", group.dir))).collect::<Result<Vec<_>, _>>()?;
        let ground = raws.iter().map(|r| r.bbox.3).max().unwrap_or(0) as f32;
        let mean_x = raws.iter().map(|r| r.feet_x).sum::<f32>() / raws.len().max(1) as f32;
        for (pi, shift) in dye.shifts.iter().enumerate() {
            for r in &raws {
                let (x0, y0, x1, y1) = r.bbox;
                let (w, h) = (x1 - x0, y1 - y0);
                let mut crop = Vec::with_capacity(w * h * 4);
                for y in y0..y1 {
                    crop.extend_from_slice(&r.px[(y * r.w + x0) * 4..(y * r.w + x1) * 4]);
                }
                let (ax, ay) = match group.anchor {
                    Anchor::Mean => (mean_x, ground),
                    Anchor::First => (raws[0].feet_x, ground),
                    Anchor::Feet => (r.feet_x, y1 as f32),
                    Anchor::Own => ((x0 + x1) as f32 * 0.5, y1 as f32),
                };
                let tex = texture(w, h, &dye_pixels(&crop, dye, *shift));
                self.palettes[pi][group.slot as usize].push(Frame { tex, w: w as f32, h: h as f32, ax: ax - x0 as f32, ay: ay - y0 as f32 });
            }
        }
        if group.slot == Slot::Idle {
            self.scale = self.stand / self.palettes[0][Slot::Idle as usize][0].h;
        }
        Ok(())
    }
}

/// Street scenery.
pub struct StageArt {
    pub sky: Texture2D,
    pub city: Texture2D,
    /// Building fronts, tiled along the far side of the street.
    pub fronts: Vec<Texture2D>,
    pub brick: Texture2D,
    pub vending: Vec<Texture2D>,
    /// The lamp post, and the light it gives on the same canvas.
    pub lamp: Texture2D,
    pub lamp_glow: Texture2D,
    pub gate: Texture2D,
}

pub struct Assets {
    pub light: Body,
    pub medium: Body,
    pub heavy: Body,
    pub stage: StageArt,
    /// Draws a body with a flat-colour mix and a desaturation amount; `None` if the shader would not build.
    pub body_mat: Option<Material>,
}

impl Assets {
    pub fn body(&self, b: BodyType) -> &Body {
        match b {
            BodyType::Light => &self.light,
            BodyType::Medium => &self.medium,
            BodyType::Heavy => &self.heavy,
        }
    }
}

const BODY_FRAGMENT: &str = r#"#version 100
precision lowp float;
varying vec4 color;
varying vec2 uv;
uniform sampler2D Texture;
uniform vec4 Mix;
uniform float Grey;
void main() {
    vec4 t = texture2D(Texture, uv);
    float g = dot(t.rgb, vec3(0.3, 0.59, 0.11));
    vec3 c = mix(t.rgb, vec3(g), Grey);
    c = mix(c, Mix.rgb, Mix.a);
    gl_FragColor = vec4(c, t.a) * color;
}"#;

const BODY_VERTEX: &str = r#"#version 100
attribute vec3 position;
attribute vec2 texcoord;
attribute vec4 color0;
varying lowp vec2 uv;
varying lowp vec4 color;
uniform mat4 Model;
uniform mat4 Projection;
void main() {
    gl_Position = Projection * Model * vec4(position, 1);
    color = color0 / 255.0;
    uv = texcoord;
}"#;

fn body_material() -> Option<Material> {
    let blend = BlendState::new(Equation::Add, BlendFactor::Value(BlendValue::SourceAlpha), BlendFactor::OneMinusValue(BlendValue::SourceAlpha));
    load_material(
        ShaderSource::Glsl { vertex: BODY_VERTEX, fragment: BODY_FRAGMENT },
        MaterialParams {
            pipeline_params: PipelineParams { color_blend: Some(blend), ..Default::default() },
            uniforms: vec![UniformDesc::new("Mix", UniformType::Float4), UniformDesc::new("Grey", UniformType::Float1)],
            ..Default::default()
        },
    )
    .map_err(|e| eprintln!("game: body shader unavailable ({e}); hit flashes fall back to tints"))
    .ok()
}

/// Loads the art a piece at a time, so a progress bar can be drawn in between.
pub struct Loader {
    light: Body,
    medium: Body,
    heavy: Body,
    stage: Option<StageArt>,
    done: usize,
}

impl Loader {
    pub fn new() -> Loader {
        Loader {
            light: Body::new(125.0, LIGHT_DYE.shifts.len()),
            medium: Body::new(140.0, MEDIUM_DYE.shifts.len()),
            heavy: Body::new(160.0, HEAVY_DYE.shifts.len()),
            stage: None,
            done: 0,
        }
    }

    fn total() -> usize {
        LIGHT_GROUPS.len() + MEDIUM_GROUPS.len() + HEAVY_GROUPS.len() + 1
    }

    /// Load the next piece. Returns progress in 0..=1; at 1 everything is in.
    pub fn step(&mut self) -> Result<f32, String> {
        let i = self.done;
        let (l, m) = (LIGHT_GROUPS.len(), MEDIUM_GROUPS.len());
        if i < l {
            self.light.load_group(CHAD, &LIGHT_GROUPS[i], &LIGHT_DYE)?;
        } else if i < l + m {
            self.medium.load_group(SARGENT, &MEDIUM_GROUPS[i - l], &MEDIUM_DYE)?;
        } else if i < l + m + HEAVY_GROUPS.len() {
            self.heavy.load_group(TAXMAN, &HEAVY_GROUPS[i - l - m], &HEAVY_DYE)?;
        } else if self.stage.is_none() {
            let e = "stages/stage_01/stage_elements";
            let one = |rel: &str| load_texture_file(&format!("{e}/{rel}"));
            self.stage = Some(StageArt {
                sky: one("skyboxes/area_1_skybox_1_0")?,
                city: one("buildings/cityscape_00")?,
                fronts: vec![
                    one("buildings/area_2_fire_tiger_steakhouse_all")?,
                    one("buildings/walls/stone_wall/area_2_stonewall")?,
                    one("buildings/area_2_java_bean_dream_all")?,
                    one("buildings/foster_mart/area_2_foster_mart_store_all")?,
                ],
                brick: one("buildings/walls/brick_wall/brick_pattern_grayscale")?,
                vending: vec![
                    one("vending_machines/vending_machines_clean_separated_red_50")?,
                    one("vending_machines/vending_machines_clean_separated_blue_50")?,
                    one("vending_machines/vending_machines_clean_separated_yellow_50")?,
                ],
                lamp: one("street_poles/lamp_poles/streetlamp_revised_2_01_50")?,
                lamp_glow: one("street_poles/lamp_poles/streetlamp_revised_2_00_50")?,
                gate: one("gates/tori_gate/tori_gate_front")?,
            });
        }
        self.done = (self.done + 1).min(Self::total());
        Ok(self.done as f32 / Self::total() as f32)
    }

    pub fn finish(self) -> Result<Assets, String> {
        let stage = self.stage.ok_or("art was not fully loaded")?;
        Ok(Assets { light: self.light, medium: self.medium, heavy: self.heavy, stage, body_mat: body_material() })
    }
}

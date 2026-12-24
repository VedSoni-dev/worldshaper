//! Material table: one row per `BlockId`, derived from the block's look, tags and effective properties.
//! A block created at runtime is one new row; nothing else is rebuilt.
use ws_types::*;

pub const MAX_MATERIALS: usize = 8192;

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, bytemuck::Pod, bytemuck::Zeroable)]
pub struct MaterialGpu {
    pub color_a: [f32; 4],
    pub color_b: [f32; 4],
    pub color_top: [f32; 4],
    pub emissive: [f32; 4],
    pub params: [f32; 4],
    pub params2: [f32; 4],
}

pub const SURF_MATTE: f32 = 0.0;
pub const SURF_METAL: f32 = 1.0;
pub const SURF_CRYSTAL: f32 = 2.0;
pub const SURF_FUR: f32 = 3.0;
pub const SURF_LIQUID: f32 = 4.0;
pub const SURF_GLOW: f32 = 5.0;
pub const SURF_GOO: f32 = 6.0;
pub const SURF_LEAFY: f32 = 7.0;
pub const SURF_EMBER: f32 = 8.0;
pub const SURF_ICE: f32 = 9.0;

pub fn srgb_to_linear(c: u32) -> [f32; 3] {
    let f = |s: u32| { let v = ((c >> s) & 255) as f32 / 255.0; if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) } };
    [f(16), f(8), f(0)]
}
fn to_oklab(c: [f32; 3]) -> [f32; 3] {
    let l = (0.412_221_46 * c[0] + 0.536_332_55 * c[1] + 0.051_445_995 * c[2]).cbrt();
    let m = (0.211_903_5 * c[0] + 0.680_699_5 * c[1] + 0.107_396_96 * c[2]).cbrt();
    let s = (0.088_302_46 * c[0] + 0.281_718_85 * c[1] + 0.629_978_7 * c[2]).cbrt();
    [0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s, 1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s, 0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s]
}
fn from_oklab(c: [f32; 3]) -> [f32; 3] {
    let l = (c[0] + 0.396_337_78 * c[1] + 0.215_803_76 * c[2]).powi(3);
    let m = (c[0] - 0.105_561_346 * c[1] - 0.063_854_17 * c[2]).powi(3);
    let s = (c[0] - 0.089_484_18 * c[1] - 1.291_485_5 * c[2]).powi(3);
    [(4.076_741_7 * l - 3.307_711_6 * m + 0.230_969_94 * s).max(0.0), (-1.268_438 * l + 2.609_757_4 * m - 0.341_319_38 * s).max(0.0), (-0.004_196_086_3 * l - 0.703_418_6 * m + 1.707_614_7 * s).max(0.0)]
}
/// Gouache keeps natural colours quiet so that glowing and magical things stand out: soft cap on OKLab chroma.
pub fn paint(c: u32, natural: bool) -> [f32; 3] { paint_as(c, natural, false) }
/// `stone`: rock is kept close to neutral grey, so the cool shadow light tints it instead of stacking on a violet base.
pub fn paint_as(c: u32, natural: bool, stone: bool) -> [f32; 3] {
    let lin = srgb_to_linear(c);
    if !natural { return lin; }
    let mut lab = to_oklab(lin);
    if stone { lab[1] = lab[1] * 0.3 + 0.002; lab[2] = lab[2] * 0.3 + 0.004; }
    let ch = (lab[1] * lab[1] + lab[2] * lab[2]).sqrt();
    const KNEE: f32 = 0.105;
    if ch > KNEE { let k = (KNEE + (ch - KNEE) * 0.45) / ch; lab[1] *= k; lab[2] *= k; }
    from_oklab(lab)
}

fn pattern_scale(p: Pattern) -> f32 {
    match p {
        Pattern::Planks | Pattern::Bricks | Pattern::Tiles | Pattern::Weave | Pattern::Runes | Pattern::Scales | Pattern::Rings | Pattern::Dots => 0.5,
        // leaves are drawn at their real size, about a hand long
        Pattern::Leaves => 1.0,
        // 2.67 m per tile: fine enough to stay crisp underfoot, and out of step with the block grid so no block repeats its neighbour
        _ => 0.375,
    }
}

struct Tags { stone: Sym, ore: Sym, metal: Sym, crystal: Sym, glass: Sym, ice: Sym, leaf: Sym, plant: Sym, grass: Sym, crop: Sym, flower: Sym, sapling: Sym, magic: Sym, light: Sym, cloth: Sym, natural: Sym, fungus: Sym, liquid: Sym, built: Sym }
impl Tags {
    fn new() -> Self {
        let s = Sym::new;
        Tags { stone: s("stone"), ore: s("ore"), metal: s("metal"), crystal: s("crystal"), glass: s("glass"), ice: s("ice"), leaf: s("leaf"), plant: s("plant"), grass: s("grass"), crop: s("crop"), flower: s("flower"), sapling: s("sapling"), magic: s("magic"), light: s("light"), cloth: s("cloth"), natural: s("natural"), fungus: s("fungus"), liquid: s("liquid"), built: s("built") }
    }
}

pub fn material_of(def: &BlockDef, props: &Props, t: &TagsRef) -> MaterialGpu {
    let t = &t.0;
    let has = |s: Sym| def.tags.contains(&s);
    let glow = props.get(Prop::Glow) as f32 / 100.0;
    let heat = props.get(Prop::Heat) as f32 / 100.0;
    let special = glow > 0.1 || has(t.crystal) || has(t.magic) || has(t.light) || props.get(Prop::Magic) > 20;
    let look = def.look;
    let stone = has(t.stone) && !has(t.ore);
    let a = paint_as(look.base, !special, stone);
    let b = paint_as(look.accent, !special, stone);
    let top = if look.top & 0xFF_FFFF != 0 { let c = paint(look.top, !special); [c[0], c[1], c[2], 1.0] } else { [0.0; 4] };
    let living = has(t.leaf) || has(t.plant) || has(t.grass) || has(t.crop) || has(t.sapling);
    let fluid = props.get(Prop::Fluid) > 50 || def.shape == Shape::Liquid || has(t.liquid);
    let class = if fluid { SURF_LIQUID }
        else if has(t.metal) { SURF_METAL }
        else if has(t.ice) || props.get(Prop::Cold) > 60 && props.get(Prop::Slick) > 40 { SURF_ICE }
        else if has(t.crystal) || has(t.glass) { SURF_CRYSTAL }
        else if heat > 0.6 { SURF_EMBER }
        else if glow > 0.4 { SURF_GLOW }
        else if has(t.leaf) || (living && def.shape != Shape::Cube) { SURF_LEAFY }
        else if look.pattern == Pattern::Fur || has(t.cloth) { SURF_FUR }
        else if props.get(Prop::Sticky) > 50 || props.get(Prop::Bouncy) > 60 { SURF_GOO }
        else { SURF_MATTE };
    let mut emissive = [0.0f32; 4];
    if glow > 0.1 {
        let k = glow * glow * 3.2 + glow * 0.5;
        // Emission keeps the hue of the brighter of the two paints.
        let src = if b[0] + b[1] + b[2] > a[0] + a[1] + a[2] { b } else { a };
        let m = src[0].max(src[1]).max(src[2]).max(0.05);
        emissive = [src[0] / m * k, src[1] / m * k, src[2] / m * k, if props.get(Prop::Alive) > 30 { 0.15 } else { 0.04 }];
    }
    if heat > 0.6 { let k = (heat - 0.5) * 1.6; emissive[0] += 1.0 * k; emissive[1] += 0.32 * k; emissive[2] += 0.06 * k; emissive[3] = emissive[3].max(0.2); }
    let slick = props.get(Prop::Slick) as f32 / 100.0;
    let rough = if class == SURF_METAL { 0.45 - slick * 0.3 } else { 1.0 - slick * 0.8 };
    let sway = match def.shape { Shape::Cross | Shape::Tuft | Shape::Crop | Shape::Hanging => 0.7, _ if has(t.leaf) => 0.35, _ => 0.0 };
    let opaque = props.get(Prop::Opaque) as f32 / 100.0;
    let alpha = if fluid { 0.72 } else if has(t.glass) || has(t.crystal) || has(t.ice) { (0.22 + opaque * 0.6).min(0.9) } else { 1.0 };
    let mask = if has(t.leaf) { 1.0 }
        else if has(t.flower) { 3.0 }
        else if def.shape == Shape::Tuft || has(t.grass) && def.shape != Shape::Cube { 2.0 }
        else if def.shape == Shape::Crop { 5.0 }
        else if def.shape == Shape::Cross || has(t.sapling) || has(t.plant) && def.shape != Shape::Cube { 4.0 }
        else if def.shape == Shape::Hanging { 6.0 }
        else if has(t.fungus) && def.shape != Shape::Cube { 7.0 }
        else { 0.0 };
    let weather = if fluid || glow > 0.3 || heat > 0.5 { 0.0 } else if has(t.built) { 0.6 } else { 1.0 };
    let _ = t.natural;
    MaterialGpu {
        color_a: [a[0], a[1], a[2], look.pattern as u8 as f32],
        color_b: [b[0], b[1], b[2], (look.contrast.min(100) as f32) / 100.0],
        color_top: top,
        emissive,
        params: [class, rough.clamp(0.05, 1.0), sway, alpha],
        params2: [pattern_scale(look.pattern), if living { 1.0 } else { 0.0 }, mask, weather],
    }
}

pub struct TagsRef(Tags);
impl Default for TagsRef { fn default() -> Self { TagsRef(Tags::new()) } }

/// Fills `out` with one row per block id (up to `MAX_MATERIALS`). Row 0 (air) is a neutral grey.
pub fn build(reg: &Registry, out: &mut Vec<MaterialGpu>) {
    let tags = TagsRef::default();
    out.clear();
    let n = reg.blocks.len().min(MAX_MATERIALS);
    for i in 0..n {
        let def = &reg.blocks[i];
        let props = reg.eff_blocks.get(i).unwrap_or(&def.props);
        out.push(material_of(def, props, &tags));
    }
    if out.is_empty() { out.push(MaterialGpu { color_a: [0.5, 0.5, 0.5, 1.0], color_b: [0.4, 0.4, 0.4, 0.5], params: [0.0, 1.0, 0.0, 1.0], params2: [0.25, 0.0, 0.0, 1.0], ..Default::default() }); }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn oklab_round_trip_and_cap() {
        for c in [0x7E9A5Bu32, 0xFF0000, 0x00FF40, 0x202020, 0xF0F0F0, 0x3355FF] {
            let lin = srgb_to_linear(c);
            let back = from_oklab(to_oklab(lin));
            for i in 0..3 { assert!((lin[i] - back[i]).abs() < 2e-3, "{c:x} {lin:?} {back:?}"); }
            let p = to_oklab(paint(c, true));
            assert!((p[1] * p[1] + p[2] * p[2]).sqrt() < 0.21, "chroma capped for {c:x}");
        }
        // A muted colour passes through unchanged.
        let q = srgb_to_linear(0x8A8478); let p = paint(0x8A8478, true);
        for i in 0..3 { assert!((q[i] - p[i]).abs() < 1e-3); }
    }
    #[test]
    fn glow_blocks_emit_and_plain_ones_do_not() {
        let tags = TagsRef::default();
        let mut d = BlockDef::default();
        d.props.set(Prop::Glow, 80);
        assert!(material_of(&d, &d.props.clone(), &tags).emissive[0] > 1.0);
        let d = BlockDef::default();
        assert_eq!(material_of(&d, &d.props.clone(), &tags).emissive, [0.0; 4]);
    }
}

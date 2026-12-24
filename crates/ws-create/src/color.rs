//! Oklab colour maths for mixing parents into something that looks like neither.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lab { pub l: f32, pub a: f32, pub b: f32 }

fn lin(c: u32) -> f32 { let v = c as f32 / 255.0; if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) } }
fn unlin(v: f32) -> u32 { let v = v.clamp(0.0, 1.0); let s = if v <= 0.003_130_8 { v * 12.92 } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 }; (s * 255.0 + 0.5) as u32 }

pub fn to_lab(rgb: u32) -> Lab {
    let (r, g, b) = (lin((rgb >> 16) & 255), lin((rgb >> 8) & 255), lin(rgb & 255));
    let l = (0.412_221_46 * r + 0.536_332_55 * g + 0.051_445_995 * b).cbrt();
    let m = (0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b).cbrt();
    let s = (0.088_302_46 * r + 0.281_718_85 * g + 0.629_978_7 * b).cbrt();
    Lab { l: 0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s, a: 1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s, b: 0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s }
}
pub fn from_lab(c: Lab) -> u32 {
    let l = (c.l + 0.396_337_78 * c.a + 0.215_803_76 * c.b).powi(3);
    let m = (c.l - 0.105_561_346 * c.a - 0.063_854_17 * c.b).powi(3);
    let s = (c.l - 0.089_484_18 * c.a - 1.291_485_5 * c.b).powi(3);
    let r = 4.076_741_7 * l - 3.307_711_6 * m + 0.230_969_94 * s;
    let g = -1.268_438 * l + 2.609_757_4 * m - 0.341_319_38 * s;
    let b = -0.004_196_086_3 * l - 0.703_418_6 * m + 1.707_614_7 * s;
    (unlin(r) << 16) | (unlin(g) << 8) | unlin(b)
}
/// t = 0 gives a, 1 gives b.
pub fn mix(a: u32, b: u32, t: f32) -> u32 {
    let (x, y) = (to_lab(a), to_lab(b)); let t = t.clamp(0.0, 1.0);
    from_lab(Lab { l: x.l + (y.l - x.l) * t, a: x.a + (y.a - x.a) * t, b: x.b + (y.b - x.b) * t })
}
pub fn chroma(c: u32) -> f32 { let x = to_lab(c); (x.a * x.a + x.b * x.b).sqrt() }
/// Keep the painterly low-saturation look.
pub fn clamp_chroma(c: u32, max: f32) -> u32 { let mut x = to_lab(c); let ch = (x.a * x.a + x.b * x.b).sqrt(); if ch > max && ch > 0.0 { let k = max / ch; x.a *= k; x.b *= k; } from_lab(x) }
pub fn rotate(c: u32, deg: f32) -> u32 { let x = to_lab(c); let (s, k) = deg.to_radians().sin_cos(); from_lab(Lab { l: x.l, a: x.a * k - x.b * s, b: x.a * s + x.b * k }) }
pub fn lighten(c: u32, d: f32) -> u32 { let mut x = to_lab(c); x.l = (x.l + d).clamp(0.05, 0.98); from_lab(x) }
pub fn dist(a: u32, b: u32) -> f32 { let (x, y) = (to_lab(a), to_lab(b)); ((x.l - y.l).powi(2) + (x.a - y.a).powi(2) + (x.b - y.b).powi(2)).sqrt() }
pub fn lightness(c: u32) -> f32 { to_lab(c).l }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn round_trip_and_mix() {
        for c in [0x000000u32, 0xFFFFFF, 0x7E9A5B, 0xC8643C, 0x8FB4C8, 0x123456] {
            let back = from_lab(to_lab(c));
            for sh in [16, 8, 0] { assert!(((c >> sh) & 255).abs_diff((back >> sh) & 255) <= 1, "{c:06x} -> {back:06x}"); }
        }
        assert_eq!(mix(0x102030, 0xA0B0C0, 0.0), from_lab(to_lab(0x102030)));
        assert!(chroma(clamp_chroma(0xFF0000, 0.12)) <= 0.125);
    }
}

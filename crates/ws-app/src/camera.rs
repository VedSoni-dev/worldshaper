//! Camera maths. Yaw 0 looks north (-Z), positive turns east (+X); pitch is positive upwards.
//! Mouse look is applied here on the main thread in the same frame as the mouse event; only position lags a tick.
use crate::meshing::MeshDirector;
use glam::Vec3;
use std::f32::consts::{FRAC_PI_2, TAU};
use ws_render::Camera;
use ws_types::*;

pub const PITCH_LIMIT: f32 = FRAC_PI_2 - 0.02;
/// Radians per mouse count at 100% sensitivity.
pub const LOOK_SPEED: f32 = 0.0022;

pub fn forward(yaw: f32, pitch: f32) -> Vec3 { Vec3::new(yaw.sin() * pitch.cos(), pitch.sin(), -yaw.cos() * pitch.cos()) }
pub fn wrap_angle(a: f32) -> f32 { let mut a = a % TAU; if a > std::f32::consts::PI { a -= TAU; } if a < -std::f32::consts::PI { a += TAU; } a }
/// Yaw and pitch that look from `from` at `to`.
pub fn aim(from: Vec3, to: Vec3) -> (f32, f32) {
    let d = to - from;
    let flat = (d.x * d.x + d.z * d.z).sqrt();
    (d.x.atan2(-d.z), d.y.atan2(flat.max(1e-4)).clamp(-PITCH_LIMIT, PITCH_LIMIT))
}

#[derive(Clone, Copy, Debug)]
pub struct Look {
    pub yaw: f32, pub pitch: f32, pub third_person: bool,
    bob_phase: f32, bob_amount: f32, fov_kick: f32, orbit: f32, orbit_y: f32,
    /// 0..1 into a conversation, and how far the eye has stepped back for it.
    talk: f32, back: f32,
}
impl Default for Look { fn default() -> Self { Look { yaw: 0.0, pitch: 0.0, third_person: false, bob_phase: 0.0, bob_amount: 0.0, fov_kick: 0.0, orbit: 0.6, orbit_y: f32::NAN, talk: 0.0, back: 0.0 } } }

impl Look {
    /// Raw mouse counts.
    pub fn mouse(&mut self, dx: f32, dy: f32, s: &AppSettings) {
        let k = LOOK_SPEED * (s.mouse_sensitivity_pct as f32 / 100.0).clamp(0.05, 4.0);
        self.yaw = wrap_angle(self.yaw + dx * k);
        let dy = if s.invert_y { -dy } else { dy };
        self.pitch = (self.pitch - dy * k).clamp(-PITCH_LIMIT, PITCH_LIMIT);
    }

    /// While someone is being talked to the view turns to them, comes in a little, and steps back when they stand too
    /// close to be seen. `head` = where theirs is.
    pub fn talk(&mut self, head: Option<Vec3>, p: &PlayerView, dt: f32, s: &AppSettings) {
        let k = |r: f32| 1.0 - (-dt * r).exp();
        self.talk += (if head.is_some() { 1.0 } else { 0.0 } - self.talk) * k(4.0);
        let mut back = 0.0;
        if let Some(h) = head {
            let eye = p.pos + Vec3::new(0.0, if p.eye > 0.1 { p.eye } else { 1.62 }, 0.0);
            // aimed from where the eye will stand once it has stepped back, head in the upper middle
            let flat = Vec3::new(h.x - eye.x, 0.0, h.z - eye.z); let far = flat.normalize_or(Vec3::NEG_Z) * flat.length().max(2.3);
            let (yaw, pitch) = aim(Vec3::new(h.x, eye.y, h.z) - far, h - Vec3::Y * 0.3);
            let r = if s.reduce_motion { 3.0 } else { 5.0 };
            self.yaw = wrap_angle(self.yaw + wrap_angle(yaw - self.yaw) * k(r)); self.pitch += (pitch.clamp(-0.5, 0.5) - self.pitch) * k(r);
            back = (2.3 - Vec3::new(h.x - eye.x, 0.0, h.z - eye.z).length()).clamp(0.0, 2.0);
        }
        self.back += (back - self.back) * k(5.0);
    }

    /// First or third person view of the player.
    pub fn player(&mut self, p: &PlayerView, alpha: f32, dt: f32, s: &AppSettings, world: &MeshDirector, reg: Option<&Registry>) -> Camera {
        let feet = p.prev.lerp(p.pos, alpha.clamp(0.0, 1.0));
        let mut eye = feet + Vec3::new(0.0, if p.eye > 0.1 { p.eye } else { 1.62 }, 0.0);
        let calm = s.reduce_motion || !s.view_bob;
        // View bob: follows ground speed, fades out in the air.
        let target = if p.on_ground && !p.flying && !calm { (p.speed / 4.3).clamp(0.0, 1.4) } else { 0.0 };
        self.bob_amount += (target - self.bob_amount) * (1.0 - (-dt * 10.0).exp());
        self.bob_phase = (self.bob_phase + dt * (5.5 + p.speed * 1.3)) % TAU;
        let fwd = forward(self.yaw, self.pitch);
        let right = Vec3::new(self.yaw.cos(), 0.0, self.yaw.sin());
        if !self.third_person {
            eye += Vec3::Y * (self.bob_phase * 2.0).sin() * 0.035 * self.bob_amount + right * self.bob_phase.sin() * 0.025 * self.bob_amount;
        }
        // A little extra field of view while sprinting.
        let kick = if calm { 0.0 } else { ((p.speed - 5.0) / 3.0).clamp(0.0, 1.0) * 5.0 };
        self.fov_kick += (kick - self.fov_kick) * (1.0 - (-dt * 6.0).exp());
        let mut pos = eye;
        if self.back > 0.01 && !self.third_person {
            // a step back from the talk, as far as the room allows
            let flat = Vec3::new(fwd.x, 0.0, fwd.z).normalize_or_zero(); let mut d = 0.0f32;
            while d < self.back { let q = eye - flat * (d + 0.35); if reg.is_some_and(|reg| world.cell(BlockPos::from_vec(q)).is_some_and(|c| !c.is_air() && reg.bprops(c.block()).get(Prop::Solid) > 0)) { break; } d += 0.1; }
            pos -= flat * d.min(self.back);
        }
        if self.third_person {
            // Pull back until something solid is in the way.
            let mut dist = 4.5f32;
            if let Some(reg) = reg {
                let mut t = 0.3;
                while t < 4.5 {
                    let q = eye - fwd * t + Vec3::Y * 0.25 * (t / 4.5);
                    if world.cell(BlockPos::from_vec(q)).is_some_and(|c| !c.is_air() && reg.bprops(c.block()).get(Prop::Solid) > 0) { dist = (t - 0.3).max(0.2); break; }
                    t += 0.2;
                }
            }
            pos = eye - fwd * dist + Vec3::Y * 0.25 * (dist / 4.5);
        }
        Camera { pos, yaw: self.yaw, pitch: self.pitch, fov_deg: (s.fov as f32).clamp(50.0, 120.0) + self.fov_kick - 9.0 * self.talk, third_person: self.third_person }
    }

    /// Home screen: drift on a 40 m circle around the saved player position at 0.5 m/s, looking inwards.
    pub fn home(&mut self, p: &PlayerView, dt: f32, s: &AppSettings, world: &MeshDirector, reg: Option<&Registry>) -> Camera {
        const R: f32 = 20.0;
        if !s.reduce_motion { self.orbit = (self.orbit + dt * 0.5 / R) % TAU; }
        let centre = p.pos + Vec3::new(0.0, 1.6, 0.0);
        let mut pos = centre + Vec3::new(self.orbit.cos() * R, 7.0, self.orbit.sin() * R);
        // Stay above whatever ground is under the camera.
        if let Some(reg) = reg {
            let (x, z) = (pos.x.floor() as i32, pos.z.floor() as i32);
            let top = (centre.y as i32 + 48).min(WORLD_HEIGHT - 1);
            for y in (centre.y as i32 - 24..=top).rev() {
                if world.cell(BlockPos::new(x, y, z)).is_some_and(|c| !c.is_air() && reg.bprops(c.block()).get(Prop::Solid) > 0) { pos.y = pos.y.max(y as f32 + 4.5); break; }
            }
        }
        if self.orbit_y.is_nan() || (self.orbit_y - pos.y).abs() > 40.0 { self.orbit_y = pos.y; }
        self.orbit_y += (pos.y - self.orbit_y) * (1.0 - (-dt * 1.5).exp());
        pos.y = self.orbit_y;
        let (yaw, pitch) = aim(pos, centre + Vec3::new(0.0, 1.0, 0.0));
        Camera { pos, yaw, pitch, fov_deg: 60.0, third_person: true }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn yaw_zero_is_north_and_positive_turns_east() {
        assert!((forward(0.0, 0.0) - Vec3::new(0.0, 0.0, -1.0)).length() < 1e-6);
        assert!((forward(FRAC_PI_2, 0.0) - Vec3::new(1.0, 0.0, 0.0)).length() < 1e-6);
        assert!(forward(0.0, 0.5).y > 0.0);
    }
    #[test]
    fn aim_inverts_forward() {
        for (yaw, pitch) in [(0.3f32, 0.2f32), (-2.0, -0.7), (3.0, 1.1)] {
            let (y, p) = aim(Vec3::ZERO, forward(yaw, pitch) * 9.0);
            assert!((wrap_angle(y - yaw)).abs() < 1e-4 && (p - pitch).abs() < 1e-4);
        }
    }
    #[test]
    fn mouse_right_turns_right_and_pitch_is_clamped() {
        let (mut l, s) = (Look::default(), AppSettings::default());
        l.mouse(100.0, 0.0, &s);
        assert!(l.yaw > 0.0);
        l.mouse(0.0, -1e6, &s);
        assert!(l.pitch <= PITCH_LIMIT && l.pitch > 1.5);
    }
}

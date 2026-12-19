//! 18-bone GPU-skinned character actor loading Blender-built `.ssm` bodies & signature racquets.
//! Supports shot-specific animations (Topspin, Slice, Flat, Lob, Drop, StarSmash, Super),
//! Dive Saves, Knockback Stagger, Split-Step, Coiled Charge Aura, and live ball-tracking gaze.

use crate::heads::Head;
use crate::mesh::{
    add, compose_matrix, mat4_mul, mat4_transform_point, mat4_translate, mat4_trs, scale, sub,
    MeshShader, SkinnedModel, UNIT, V,
};
use crate::roster::character;
use crate::tennis::Shot;
use std::f32::consts::TAU;

#[derive(Default, Clone, Copy)]
pub struct Pose {
    pub time: f32,
    pub run: f32,
    pub charge: f32,
    pub swing: f32,
    pub shot: Shot,
    pub hand: f32,
    pub celebrate: f32,
    pub sad: f32,
    pub serve: f32,
    pub dive: f32,
    pub stagger: f32,
    pub split_step: f32,
    pub gaze: [f32; 2],
    pub aura_color: Option<u32>,
    pub aura_strength: f32,
}

pub struct Actor {
    id: usize,
    head: Head,
    body: SkinnedModel,
    racquet: SkinnedModel,
    bones_attr: i32,
}

fn ease(start: f32, end: f32, progress: f32) -> f32 {
    let amount = ((progress - start) / (end - start)).clamp(0.0, 1.0);
    amount * amount * (3.0 - 2.0 * amount)
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn blend<const N: usize>(a: [f32; N], b: [f32; N], t: f32) -> [f32; N] {
    std::array::from_fn(|i| lerp(a[i], b[i], t))
}

impl Actor {
    pub fn new(id: usize, bones_attr: i32) -> Self {
        let key = character(id).key;
        let body = SkinnedModel::load(format!("assets/models/body_{key}.ssm"), bones_attr);
        let racquet = SkinnedModel::load(format!("assets/models/racquet_{id}.ssm"), bones_attr);
        Self {
            id,
            head: Head::new(id),
            body,
            racquet,
            bones_attr,
        }
    }

    pub fn draw(&self, at: V, yaw: f32, pose: Pose, shader: &MeshShader) {
        self.draw_with_contact(at, yaw, pose, None, shader);
    }

    pub fn draw_with_contact(
        &self,
        at: V,
        yaw: f32,
        pose: Pose,
        contact: Option<V>,
        shader: &MeshShader,
    ) {
        let time = pose.time;
        let phase = self.id as f32 * 1.51;
        let hand = if pose.hand < 0.0 { -1.0 } else { 1.0 };
        let breath = (time * 3.8 + phase).sin();
        let sway = (time * 1.95 + phase).sin();

        let cheer = ease(0.04, 0.22, pose.celebrate) * (1.0 - ease(0.82, 1.0, pose.celebrate));
        let droop = ease(0.03, 0.45, pose.sad);
        let dive = (pose.dive * 3.2).clamp(0.0, 1.0);
        let stagger = (pose.stagger * 3.5).clamp(0.0, 1.0);
        let play = (1.0 - cheer) * (1.0 - droop) * (1.0 - dive * 0.7);
        let run = pose.run * play;
        let (stride, step) = (time * 13.8 + phase).sin_cos();

        let toss = pose.serve * (1.0 - ease(0.08, 0.25, pose.swing)) * play;
        let windup = pose.charge.max(ease(0.0, 0.11, pose.swing));
        let load = windup * (1.0 - ease(0.11, 0.26, pose.swing)) * (1.0 - toss) * play;
        let drive = ease(0.10, 0.24, pose.swing) * (1.0 - ease(0.56, 1.0, pose.swing)) * play;
        let follow = ease(0.24, 0.58, pose.swing);
        let overhead =
            matches!(pose.shot, Shot::StarSmash | Shot::Super) && (drive > 0.05 || load > 0.2);

        let hop = |s: f32, e: f32| {
            let p = ((pose.celebrate - s) / (e - s)).clamp(0.0, 1.0);
            4.0 * p * (1.0 - p)
        };
        let mut jump = 0.36 * (hop(0.14, 0.49) + hop(0.56, 0.87) * 0.72);
        // Split-step micro-hop when opponent hits!
        jump += 0.11 * (pose.split_step * std::f32::consts::PI).sin().max(0.0);
        if overhead {
            jump += 0.32 * drive;
        }
        if let Some(ball) = contact {
            let lock = drive * (1.0 - ease(0.26, 0.58, pose.swing));
            jump += (ball[1] - at[1] - 1.75).clamp(0.0, 0.34) * lock;
        }

        let dip = 0.11 * load + 0.08 * droop + 0.20 * dive + 0.07 * stagger;
        let bob =
            (run * (0.075 * step.abs() - 0.05) + 0.015 * breath * (1.0 - run)) * (1.0 - drive);
        let wave = (pose.celebrate * TAU * 2.4).sin() * cheer;

        // Torso & hip angles in character local space (+Z forward, +Y up, +X right)
        let hip_y = 0.85 + jump + bob - dip;
        let hip_z = 0.05 * run + 0.08 * drive - 0.14 * stagger + 0.22 * dive;
        let hip_yaw = hand * (34.0 * load + 18.0 * toss - drive * (22.0 + 44.0 * follow))
            - 9.0 * run * stride;
        let hip_pitch =
            10.0 * run + 12.0 * load + 15.0 * drive + 42.0 * dive - 22.0 * stagger + 12.0 * droop;
        let hip_roll = -hand * (10.0 * load + (14.0 - 28.0 * follow) * drive) + 4.0 * wave;

        // Shot-specific swinging arm kinematics (Right=+1, Left=-1)
        // [upper_yaw, upper_roll(lift), fore_yaw, fore_roll, wrist_pitch, wrist_yaw, wrist_roll]
        let (swing_start, swing_end) = match pose.shot {
            Shot::Slice => (
                [42.0, 38.0, 18.0, 12.0, 26.0, 15.0, -35.0], // High-to-low slice carve!
                [-68.0, -34.0, -45.0, -18.0, -18.0, -48.0, 15.0],
            ),
            Shot::Lob | Shot::Drop => (
                [26.0, -48.0, 15.0, -25.0, -32.0, 8.0, 22.0], // Low underhand scoop!
                [-42.0, 48.0, -35.0, 28.0, 24.0, -30.0, -18.0],
            ),
            Shot::StarSmash | Shot::Super => (
                [28.0, 74.0, 24.0, 44.0, -15.0, 12.0, 10.0], // High trophy overhead smash!
                [-82.0, -22.0, -68.0, -20.0, 35.0, -65.0, -28.0],
            ),
            Shot::Flat => (
                [56.0, -6.0, 22.0, -4.0, 0.0, 24.0, 0.0], // Horizontal laser drive!
                [-96.0, 8.0, -82.0, 12.0, 6.0, -78.0, -10.0],
            ),
            _ => (
                // Topspin low-to-high whip brush!
                [52.0, -28.0, 20.0, -16.0, -16.0, 22.0, 14.0],
                [-92.0, 44.0, -78.0, 34.0, 22.0, -72.0, -20.0],
            ),
        };

        let ready_arm = [
            16.0 + 36.0 * stride * run * hand,
            -46.0 + 4.0 * breath,
            -55.0 + 42.0 * stride * run * hand,
            -12.0,
            -4.0,
            10.0,
            24.0,
        ];
        let coiled = blend(ready_arm, swing_start, load.max(toss));
        let struck = blend(swing_start, swing_end, follow);
        let mut active_arm = blend(coiled, struck, drive);
        if cheer > 0.01 {
            active_arm = blend(
                active_arm,
                [-8.0, 62.0 + wave * 12.0, -14.0, 46.0, 0.0, 8.0, 48.0],
                cheer,
            );
        }
        if droop > 0.01 {
            active_arm = blend(
                active_arm,
                [12.0, -68.0, -25.0, -54.0, 18.0, -30.0, -20.0],
                droop,
            );
        }
        if dive > 0.01 {
            active_arm = blend(active_arm, [-12.0, 8.0, -6.0, 6.0, 0.0, -10.0, 0.0], dive);
        }

        let free_pump = -stride * run * hand;
        let mut free_arm = [
            -16.0 + 42.0 * free_pump,
            -48.0 + 4.0 * breath + 55.0 * toss + 58.0 * cheer,
            -38.0 + 35.0 * free_pump,
            -18.0 + 45.0 * cheer,
        ];
        if droop > 0.01 {
            free_arm = blend(free_arm, [-12.0, -68.0, -20.0, -52.0], droop);
        }

        // Compute 18-bone hierarchical world-in-actor matrices!
        let rest = &self.body.rest_bones;
        let mut world = [[0.0f32; 16]; 18];
        let mut skin = [[0.0f32; 16]; 18];

        let ident = mat4_translate([0.0, 0.0, 0.0]);
        let joint =
            |parent_m: [f32; 16], child: usize, parent: usize, rot: V, extra_t: V| -> [f32; 16] {
                let rel = add(sub(rest[child], rest[parent]), extra_t);
                mat4_mul(parent_m, mat4_trs(rel, rot))
            };

        // 0 Root -> 1 Hips -> 2 Spine -> 3 Chest -> 4 Neck
        world[0] = ident;
        world[1] = mat4_trs(
            [0.0, hip_y, hip_z],
            [hip_pitch * 0.45, hip_yaw * 0.45, hip_roll * 0.45],
        );
        world[2] = joint(
            world[1],
            2,
            1,
            [hip_pitch * 0.35, hip_yaw * 0.35, hip_roll * 0.35],
            [0.0; 3],
        );
        world[3] = joint(
            world[2],
            3,
            2,
            [hip_pitch * 0.25, hip_yaw * 0.25, hip_roll * 0.25],
            [0.0; 3],
        );
        world[4] = joint(
            world[3],
            4,
            3,
            [
                -hip_pitch * 0.35 + 14.0 * droop - 12.0 * toss,
                -hip_yaw * 0.3,
                0.0,
            ],
            [0.0; 3],
        );

        // Legs: Left (5,6,7) and Right (8,9,10)
        for (side_idx, s) in [(-1.0f32, 5usize), (1.0f32, 8usize)]
            .into_iter()
            .enumerate()
        {
            let side = s.0;
            let tb = s.1;
            let sb = tb + 1;
            let fb = tb + 2;
            let leg_stride = stride * side * run;
            let lunge = if (side > 0.0) == (hand > 0.0) {
                1.0
            } else {
                -1.0
            };
            let thigh_p =
                -32.0 * leg_stride - 26.0 * load * lunge - 36.0 * drive * lunge - 25.0 * dive
                    + 35.0 * jump;
            let knee_p = (36.0 * leg_stride.max(0.0)
                + 28.0 * load
                + 32.0 * drive
                + 24.0 * jump
                + 18.0 * dive)
                .clamp(0.0, 88.0);
            let roll = side * (6.0 + 8.0 * load + 10.0 * jump);
            world[tb] = joint(world[1], tb, 1, [thigh_p, side * 8.0, roll], [0.0; 3]);
            world[sb] = joint(world[tb], sb, tb, [knee_p, 0.0, 0.0], [0.0; 3]);
            world[fb] = joint(
                world[sb],
                fb,
                sb,
                [-(thigh_p + knee_p) * 0.65, 0.0, -roll * 0.5],
                [0.0; 3],
            );
            let _ = side_idx;
        }

        // Arms: Left (11,12,13) and Right (14,15,16)
        // Note: in rest pose, right arm points +X, left arm points -X.
        // Rotating around Z lifts (+Z for right arm, -Z for left arm).
        for (is_right, base) in [(false, 11usize), (true, 14usize)] {
            let side = if is_right { 1.0 } else { -1.0 };
            let is_hitting = (side > 0.0) == (hand > 0.0);
            let (u_yaw, u_lift, f_yaw, f_lift) = if is_hitting {
                (
                    active_arm[0],
                    active_arm[1],
                    active_arm[2] - active_arm[0],
                    active_arm[3] - active_arm[1],
                )
            } else {
                (
                    free_arm[0],
                    free_arm[1],
                    free_arm[2] - free_arm[0],
                    free_arm[3] - free_arm[1],
                )
            };
            world[base] = joint(
                world[3],
                base,
                3,
                [0.0, side * u_yaw, side * u_lift],
                [0.0; 3],
            );
            world[base + 1] = joint(
                world[base],
                base + 1,
                base,
                [0.0, side * f_yaw, side * f_lift],
                [0.0; 3],
            );
            let wrist_rot = if is_hitting {
                [active_arm[4], side * active_arm[5], side * active_arm[6]]
            } else {
                [0.0; 3]
            };
            world[base + 2] = joint(world[base + 1], base + 2, base + 1, wrist_rot, [0.0; 3]);
        }

        // Bone 17: Dynamic spring-lag Skirt / Scarf / Tail bone!
        let skirt_pitch = -18.0 * run - 16.0 * drive - 24.0 * dive + 12.0 * jump;
        let skirt_yaw = -hip_yaw * 0.55 + (time * 8.2).sin() * (3.0 + 7.0 * run);
        let skirt_roll = -hip_roll * 0.6;
        world[17] = joint(
            world[1],
            17,
            1,
            [skirt_pitch, skirt_yaw, skirt_roll],
            [0.0; 3],
        );

        for i in 0..18 {
            let inv_bind = mat4_translate(scale(rest[i], -1.0));
            skin[i] = mat4_mul(world[i], inv_bind);
        }

        // 1. Draw seamless GPU-skinned body (1 single draw call!)
        let actor_mat = compose_matrix(at, [0.0, yaw, 0.0], UNIT);
        let charge_glow = (pose.charge * 0.85).max(pose.aura_strength);
        let rim_hex = pose
            .aura_color
            .or_else(|| (pose.charge > 0.15).then_some(crate::scene::shot_color(pose.shot)));
        shader.bind_skin(actor_mat, &skin, rim_hex, charge_glow);
        self.body.draw(self.bones_attr);

        // 2. Draw signature 3D racquet locked tightly to active gripping hand bone!
        let hand_bone = if hand > 0.0 { 16 } else { 13 };
        let hand_local = mat4_transform_point(world[hand_bone], [0.0, 0.0, 0.0]);
        let actor_m4 = mat4_trs(at, [0.0, yaw, 0.0]);
        let hand_world = mat4_transform_point(actor_m4, hand_local);
        let rac_rot = [
            active_arm[4],
            yaw + if hand > 0.0 {
                active_arm[0] + active_arm[5]
            } else {
                180.0 - (active_arm[0] + active_arm[5])
            },
            active_arm[1] * 0.4 + active_arm[6],
        ];
        let rac_mat = compose_matrix(hand_world, rac_rot, UNIT);
        let rac_ident = [[
            1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1.,
        ]];
        shader.bind_skin(rac_mat, &rac_ident, rim_hex, charge_glow * 1.15);
        self.racquet.draw(self.bones_attr);

        // 3. Draw expressive sculpted head + dynamic spring-lag hair!
        shader.restore();
        let neck_local = mat4_transform_point(world[4], [0.0, 0.44, 0.02]);
        let head_world = mat4_transform_point(actor_m4, neck_local);
        let head_rot = [
            -3.0 + 2.0 * breath + 3.0 * run - 14.0 * toss + 22.0 * droop - 6.0 * cheer
                + 8.0 * drive
                + 18.0 * dive,
            yaw + 4.0 * sway + hand * (10.0 * load + (10.0 - 22.0 * follow) * drive) + 10.0 * wave,
            -2.5 * sway + 5.0 * wave - 8.0 * droop - hand * (6.0 * load + 7.0 * drive),
        ];
        let mood = if drive > 0.34 {
            2.0
        } else if stagger > 0.2 {
            -0.5 // Shocked 'O' gasp!
        } else {
            cheer - droop
        };
        let brow = (pose.charge * 0.9 + drive * 0.8).clamp(0.0, 1.0);
        let hair_lag = [-8.0 * run - 12.0 * dive, -hip_yaw * 0.25, -hip_roll * 0.35];
        self.head.draw(
            head_world, head_rot, mood, pose.gaze, brow, hair_lag, time, shader,
        );
    }
}

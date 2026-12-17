#![allow(dead_code)]

use std::fs;
use std::path::Path;

use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Quat, Vec3};

pub const MAX_BONES: usize = 256;
const MAGIC_EVCH_V1: &[u8; 8] = b"EVCH0001";
const MAGIC_EVCH_V2: &[u8; 8] = b"EVCH0002";

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct SkinnedVertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub color: [f32; 3],
    pub joints: [u32; 4],
    pub weights: [f32; 4],
    pub uv: [f32; 2],
    pub tex_layer: u32,
}

pub struct BoneInfo {
    pub parent_index: i32,
    pub offset_matrix: Mat4,
    pub default_transform: Mat4,
    pub name: String,
}

pub struct AnimChannel {
    pub bone_index: usize,
    pub pos_keys: Vec<(f32, Vec3)>,
    pub rot_keys: Vec<(f32, Quat)>,
    pub scale_keys: Vec<(f32, Vec3)>,
}

pub struct AnimClip {
    pub name: String,
    pub duration: f32,
    pub ticks_per_second: f32,
    pub channels: Vec<AnimChannel>,
}

pub struct CharacterAsset {
    pub vertices: Vec<SkinnedVertex>,
    pub indices: Vec<u32>,
    pub bones: Vec<BoneInfo>,
    pub clips: Vec<AnimClip>,
    pub right_hand_bone: Option<usize>,
}

struct ByteReader<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> ByteReader<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }

    fn read_bytes(&mut self, len: usize) -> Result<&'a [u8], String> {
        if self.pos + len > self.data.len() {
            return Err("Unexpected EOF".to_string());
        }
        let slice = &self.data[self.pos..self.pos + len];
        self.pos += len;
        Ok(slice)
    }

    fn read_u32(&mut self) -> Result<u32, String> {
        let b = self.read_bytes(4)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    fn read_i32(&mut self) -> Result<i32, String> {
        let b = self.read_bytes(4)?;
        Ok(i32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    fn read_f32(&mut self) -> Result<f32, String> {
        let b = self.read_bytes(4)?;
        Ok(f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    fn read_string(&mut self, len: usize) -> Result<String, String> {
        let b = self.read_bytes(len)?;
        Ok(String::from_utf8_lossy(b).into_owned())
    }
}

impl CharacterAsset {
    pub fn load<P: AsRef<Path>>(path: P) -> Result<Self, String> {
        let bytes = fs::read(path).map_err(|e| format!("Failed to read character: {}", e))?;
        let mut r = ByteReader::new(&bytes);
        let magic = r.read_bytes(8)?;
        let is_v2 = if magic == MAGIC_EVCH_V2 {
            true
        } else if magic == MAGIC_EVCH_V1 {
            false
        } else {
            return Err("Invalid EVCH header".to_string());
        };

        let num_verts = r.read_u32()? as usize;
        let num_indices = r.read_u32()? as usize;
        let num_bones = r.read_u32()? as usize;
        let num_clips = r.read_u32()? as usize;

        let mut vertices = Vec::with_capacity(num_verts);
        for _ in 0..num_verts {
            let position = [r.read_f32()?, r.read_f32()?, r.read_f32()?];
            let normal = [r.read_f32()?, r.read_f32()?, r.read_f32()?];
            let color = [r.read_f32()?, r.read_f32()?, r.read_f32()?];
            let joints = [r.read_u32()?, r.read_u32()?, r.read_u32()?, r.read_u32()?];
            let weights = [r.read_f32()?, r.read_f32()?, r.read_f32()?, r.read_f32()?];
            let (uv, tex_layer) = if is_v2 {
                ([r.read_f32()?, r.read_f32()?], r.read_u32()?)
            } else {
                ([0.0, 0.0], u32::MAX)
            };
            vertices.push(SkinnedVertex {
                position,
                normal,
                color,
                joints,
                weights,
                uv,
                tex_layer,
            });
        }

        let mut indices = Vec::with_capacity(num_indices);
        for _ in 0..num_indices {
            indices.push(r.read_u32()?);
        }

        let mut bones = Vec::with_capacity(num_bones);
        for _ in 0..num_bones {
            let parent_index = r.read_i32()?;
            let mut m_off = [0.0_f32; 16];
            for v in &mut m_off {
                *v = r.read_f32()?;
            }
            let mut m_def = [0.0_f32; 16];
            for v in &mut m_def {
                *v = r.read_f32()?;
            }
            let name_len = r.read_u32()? as usize;
            let name = r.read_string(name_len)?;
            bones.push(BoneInfo {
                parent_index,
                offset_matrix: Mat4::from_cols_array(&m_off),
                default_transform: Mat4::from_cols_array(&m_def),
                name,
            });
        }

        let mut clips = Vec::with_capacity(num_clips);
        for _ in 0..num_clips {
            let name_len = r.read_u32()? as usize;
            let name = r.read_string(name_len)?;
            let duration = r.read_f32()?;
            let ticks_per_second = r.read_f32()?;
            let num_channels = r.read_u32()? as usize;
            let mut channels = Vec::with_capacity(num_channels);
            for _ in 0..num_channels {
                let bone_index = r.read_i32()? as usize;
                let np = r.read_u32()? as usize;
                let nr = r.read_u32()? as usize;
                let ns = r.read_u32()? as usize;

                let mut pos_keys = Vec::with_capacity(np);
                for _ in 0..np {
                    let t = r.read_f32()?;
                    pos_keys.push((t, Vec3::new(r.read_f32()?, r.read_f32()?, r.read_f32()?)));
                }
                let mut rot_keys = Vec::with_capacity(nr);
                for _ in 0..nr {
                    let t = r.read_f32()?;
                    rot_keys.push((
                        t,
                        Quat::from_xyzw(r.read_f32()?, r.read_f32()?, r.read_f32()?, r.read_f32()?)
                            .normalize(),
                    ));
                }
                let mut scale_keys = Vec::with_capacity(ns);
                for _ in 0..ns {
                    let t = r.read_f32()?;
                    scale_keys.push((t, Vec3::new(r.read_f32()?, r.read_f32()?, r.read_f32()?)));
                }

                channels.push(AnimChannel {
                    bone_index,
                    pos_keys,
                    rot_keys,
                    scale_keys,
                });
            }
            clips.push(AnimClip {
                name,
                duration,
                ticks_per_second,
                channels,
            });
        }

        let right_hand_bone = bones.iter().position(|b| {
            let n = b.name.to_lowercase();
            n == "hand_r" || n.ends_with("hand_r") || n.contains("righthand")
        });

        Ok(Self {
            vertices,
            indices,
            bones,
            clips,
            right_hand_bone,
        })
    }

    pub fn find_clip(&self, keywords: &[&str]) -> Option<usize> {
        for kw in keywords {
            let kw_lower = kw.to_lowercase();
            if let Some(idx) = self
                .clips
                .iter()
                .position(|c| c.name.to_lowercase().contains(&kw_lower))
            {
                return Some(idx);
            }
        }
        if self.clips.is_empty() {
            None
        } else {
            Some(0)
        }
    }

    pub fn sample_pose(&self, clip_idx: Option<usize>, time_secs: f32, out: &mut [Mat4; MAX_BONES]) {
        self.sample_pose_with_hand(clip_idx, time_secs, out);
    }

    pub fn sample_pose_with_hand(
        &self,
        clip_idx: Option<usize>,
        time_secs: f32,
        out: &mut [Mat4; MAX_BONES],
    ) -> Option<Mat4> {
        let count = self.bones.len().min(MAX_BONES);
        let locals = self.sample_locals_mat4(clip_idx, time_secs, count);
        self.finalize_pose(&locals, count, out)
    }

    pub fn sample_pose_blended(
        &self,
        prev_clip: Option<usize>,
        prev_time: f32,
        cur_clip: Option<usize>,
        cur_time: f32,
        blend: f32,
        out: &mut [Mat4; MAX_BONES],
    ) -> Option<Mat4> {
        if blend >= 0.999 || prev_clip == cur_clip {
            return self.sample_pose_with_hand(cur_clip, cur_time, out);
        }
        let count = self.bones.len().min(MAX_BONES);
        let alpha = (blend * blend * (3.0 - 2.0 * blend)).clamp(0.0, 1.0);
        let a = self.sample_locals_trs(prev_clip, prev_time, count);
        let b = self.sample_locals_trs(cur_clip, cur_time, count);

        let mut locals = Vec::with_capacity(count);
        for i in 0..count {
            let s = a[i].0.lerp(b[i].0, alpha);
            let r = a[i].1.slerp(b[i].1, alpha);
            let p = a[i].2.lerp(b[i].2, alpha);
            locals.push(Mat4::from_scale_rotation_translation(s, r, p));
        }
        self.finalize_pose(&locals, count, out)
    }

    fn sample_locals_mat4(&self, clip_idx: Option<usize>, time_secs: f32, count: usize) -> Vec<Mat4> {
        let mut locals: Vec<Mat4> = self.bones[..count]
            .iter()
            .map(|b| b.default_transform)
            .collect();

        if let Some(c_idx) = clip_idx.filter(|&i| i < self.clips.len()) {
            let clip = &self.clips[c_idx];
            let anim_time = clip_anim_time(clip, time_secs);
            for ch in &clip.channels {
                if ch.bone_index >= count {
                    continue;
                }
                let p = sample_vec3(&ch.pos_keys, anim_time, Vec3::ZERO);
                let r = sample_quat(&ch.rot_keys, anim_time, Quat::IDENTITY);
                let s = sample_vec3(&ch.scale_keys, anim_time, Vec3::ONE);
                locals[ch.bone_index] = Mat4::from_scale_rotation_translation(s, r, p);
            }
        }
        locals
    }

    fn sample_locals_trs(
        &self,
        clip_idx: Option<usize>,
        time_secs: f32,
        count: usize,
    ) -> Vec<(Vec3, Quat, Vec3)> {
        let mut trs: Vec<(Vec3, Quat, Vec3)> = self.bones[..count]
            .iter()
            .map(|b| b.default_transform.to_scale_rotation_translation())
            .collect();

        if let Some(c_idx) = clip_idx.filter(|&i| i < self.clips.len()) {
            let clip = &self.clips[c_idx];
            let anim_time = clip_anim_time(clip, time_secs);
            for ch in &clip.channels {
                if ch.bone_index >= count {
                    continue;
                }
                let p = sample_vec3(&ch.pos_keys, anim_time, Vec3::ZERO);
                let r = sample_quat(&ch.rot_keys, anim_time, Quat::IDENTITY);
                let s = sample_vec3(&ch.scale_keys, anim_time, Vec3::ONE);
                trs[ch.bone_index] = (s, r, p);
            }
        }
        trs
    }

    fn finalize_pose(
        &self,
        locals: &[Mat4],
        count: usize,
        out: &mut [Mat4; MAX_BONES],
    ) -> Option<Mat4> {
        let mut globals = vec![Mat4::IDENTITY; count];
        for i in 0..count {
            let parent = self.bones[i].parent_index;
            globals[i] = if parent >= 0 && (parent as usize) < i {
                globals[parent as usize] * locals[i]
            } else {
                locals[i]
            };
            out[i] = globals[i] * self.bones[i].offset_matrix;
        }

        self.right_hand_bone
            .filter(|&idx| idx < count)
            .map(|idx| globals[idx])
    }
}

fn clip_anim_time(clip: &AnimClip, time_secs: f32) -> f32 {
    let tps = if clip.ticks_per_second > 0.0 {
        clip.ticks_per_second
    } else {
        24.0
    };
    if clip.duration > 0.0 {
        (time_secs * tps) % clip.duration
    } else {
        0.0
    }
}

fn sample_vec3(keys: &[(f32, Vec3)], time: f32, default: Vec3) -> Vec3 {
    if keys.is_empty() {
        return default;
    }
    if keys.len() == 1 || time <= keys[0].0 {
        return keys[0].1;
    }
    for i in 0..keys.len() - 1 {
        let (t0, v0) = keys[i];
        let (t1, v1) = keys[i + 1];
        if time <= t1 {
            let alpha = if (t1 - t0).abs() > 1e-5 {
                (time - t0) / (t1 - t0)
            } else {
                0.0
            };
            return v0.lerp(v1, alpha.clamp(0.0, 1.0));
        }
    }
    keys.last().unwrap().1
}

fn sample_quat(keys: &[(f32, Quat)], time: f32, default: Quat) -> Quat {
    if keys.is_empty() {
        return default;
    }
    if keys.len() == 1 || time <= keys[0].0 {
        return keys[0].1;
    }
    for i in 0..keys.len() - 1 {
        let (t0, q0) = keys[i];
        let (t1, q1) = keys[i + 1];
        if time <= t1 {
            let alpha = if (t1 - t0).abs() > 1e-5 {
                (time - t0) / (t1 - t0)
            } else {
                0.0
            };
            return q0.slerp(q1, alpha.clamp(0.0, 1.0));
        }
    }
    keys.last().unwrap().1
}

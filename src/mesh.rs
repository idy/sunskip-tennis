//! Low-overhead static 3D mesh + 18-bone GPU-skinned mesh renderer using direct rlgl state caching.
//! Zero per-frame VBO uploads (100% Panfrost-safe at 60 FPS on Mali-G31).

use crate::courts::Court;
use raylib_sys as rl;
use std::{
    cell::Cell,
    collections::HashMap,
    f32::consts::{PI, TAU},
    path::Path,
    ptr,
};

pub type V = [f32; 3];
pub const UNIT: V = [1.0; 3];
pub const ZERO: V = [0.0; 3];

pub fn vector([x, y, z]: V) -> rl::Vector3 {
    rl::Vector3 { x, y, z }
}

pub fn add(left: V, right: V) -> V {
    std::array::from_fn(|axis| left[axis] + right[axis])
}

pub fn sub(left: V, right: V) -> V {
    std::array::from_fn(|axis| left[axis] - right[axis])
}

pub fn scale(value: V, factor: f32) -> V {
    value.map(|part| part * factor)
}

pub fn cross(left: V, right: V) -> V {
    [
        left[1] * right[2] - left[2] * right[1],
        left[2] * right[0] - left[0] * right[2],
        left[0] * right[1] - left[1] * right[0],
    ]
}

pub fn normalize(value: V) -> V {
    let length = value.iter().map(|part| part * part).sum::<f32>().sqrt();
    scale(value, length.max(0.000001).recip())
}

pub fn color(hex: u32) -> rl::Color {
    let [_, r, g, b] = hex.to_be_bytes();
    rl::Color { r, g, b, a: 255 }
}

fn pack_normal([nx, ny, nz]: V) -> [i8; 4] {
    let p = |v: f32| (v.clamp(-1.0, 1.0) * 127.0).round() as i8;
    [p(nx), p(ny), p(nz), 0]
}

fn shade(hex: u32, [nx, ny, nz]: V) -> u32 {
    let light = (-0.46 * nx + 0.78 * ny + 0.42 * nz).max(0.0);
    let sky = ny * 0.1 + 0.86;
    let highlight = (light - 0.78).max(0.0) * 58.0;
    let base = color(hex);
    u32::from_be_bytes([
        0,
        (base.r as f32 * (sky + 0.22 * light - 0.06) + highlight).min(255.0) as u8,
        (base.g as f32 * (sky + 0.19 * light - 0.02) + highlight).min(255.0) as u8,
        (base.b as f32 * (sky + 0.14 * light + 0.03) + highlight + 4.0).min(255.0) as u8,
    ])
}

#[repr(C)]
struct Vertex {
    position: V,
    normal: [i8; 4],
    tint: [u8; 4],
    uv: [u16; 2],
}

#[repr(C)]
struct SkinVertex {
    position: V,
    normal: [i8; 4],
    tint: [u8; 4],
    bones: [u8; 4], // [b0, b1, w0, w1]
}

#[derive(Default)]
pub struct Builder {
    vertices: Vec<Vertex>,
    indices: Vec<u16>,
    lookup: HashMap<[u32; 6], u16>,
}

impl Builder {
    pub fn new() -> Self {
        Self::default()
    }

    fn vertex_n(&mut self, position: V, normal: V, hex: u32) -> u16 {
        self.texel_n(position, normal, hex, [0; 2])
    }

    fn texel_n(&mut self, position: V, normal: V, hex: u32, uv: [u16; 2]) -> u16 {
        let [px, py, pz] = position.map(f32::to_bits);
        let packed_n = pack_normal(normal);
        let n_bits =
            u32::from_ne_bytes([packed_n[0] as u8, packed_n[1] as u8, packed_n[2] as u8, 0]);
        let address = (uv[0] as u32) << 16 | uv[1] as u32;
        *self
            .lookup
            .entry([px, py, pz, hex, address, n_bits])
            .or_insert_with(|| {
                let index =
                    u16::try_from(self.vertices.len()).expect("16-bit mesh capacity exceeded");
                let [_, red, green, blue] = hex.to_be_bytes();
                self.vertices.push(Vertex {
                    position,
                    normal: packed_n,
                    tint: [red, green, blue, 255],
                    uv,
                });
                index
            })
    }

    fn face_n(&mut self, points: &[V], normal: V, hex: u32) {
        let first = self.vertex_n(points[0], normal, hex);
        let mut last = self.vertex_n(points[1], normal, hex);
        for &point in &points[2..] {
            let index = self.vertex_n(point, normal, hex);
            self.indices.extend_from_slice(&[first, last, index]);
            last = index;
        }
    }

    pub fn tri(&mut self, first: V, second: V, third: V, hex: u32) {
        let normal = normalize(cross(sub(second, first), sub(third, first)));
        self.face_n(&[first, second, third], normal, shade(hex, normal));
    }

    pub fn quad(&mut self, first: V, second: V, third: V, fourth: V, hex: u32) {
        let normal = normalize(cross(sub(second, first), sub(third, first)));
        self.face_n(&[first, second, third, fourth], normal, shade(hex, normal));
    }

    pub fn flat(&mut self, first: V, second: V, third: V, fourth: V, hex: u32) {
        self.face_n(&[first, second, third, fourth], [0.0, 1.0, 0.0], hex);
    }

    pub fn surface(&mut self, corners: [(V, u32, [f32; 2]); 4]) {
        let n = normalize(cross(
            sub(corners[1].0, corners[0].0),
            sub(corners[2].0, corners[0].0),
        ));
        let [a, b, c, d] = corners.map(|(pos, col, uv)| {
            self.texel_n(pos, n, col, uv.map(|v| (v * 65535.).round() as u16))
        });
        self.indices.extend_from_slice(&[a, b, c, a, c, d]);
    }

    pub fn block(&mut self, center: V, size: V, hex: u32) {
        let corners: [V; 8] = std::array::from_fn(|index| {
            std::array::from_fn(|axis| {
                center[axis] + size[axis] * if index & (1 << axis) == 0 { -0.5 } else { 0.5 }
            })
        });
        for face in [
            [0, 2, 3, 1],
            [4, 5, 7, 6],
            [0, 4, 6, 2],
            [1, 3, 7, 5],
            [0, 1, 5, 4],
            [2, 6, 7, 3],
        ] {
            let [first, second, third, fourth] = face.map(|index| corners[index]);
            self.quad(first, second, third, fourth, hex);
        }
    }

    pub fn ball(&mut self, center: V, radii: V, hex: u32, slices: usize, rings: usize) {
        let mut previous = vec![0; slices];
        let mut current = previous.clone();
        for ring in 0..=rings {
            let (height, radius) = (PI * (ring as f32 / rings as f32 - 0.5)).sin_cos();
            for (slice, index) in current.iter_mut().enumerate() {
                let (sin, cos) = (TAU * slice as f32 / slices as f32).sin_cos();
                let normal = if ring == 0 || ring == rings {
                    [0., height, 0.]
                } else {
                    [cos * radius, height, sin * radius]
                };
                let position =
                    std::array::from_fn(|axis| center[axis] + radii[axis] * normal[axis]);
                *index = self.vertex_n(position, normal, shade(hex, normal));
            }
            if ring > 0 {
                for slice in 0..slices {
                    let next = (slice + 1) % slices;
                    if ring > 1 {
                        self.indices.extend_from_slice(&[
                            previous[slice],
                            current[slice],
                            previous[next],
                        ]);
                    }
                    if ring < rings {
                        self.indices.extend_from_slice(&[
                            current[slice],
                            current[next],
                            previous[next],
                        ]);
                    }
                }
            }
            std::mem::swap(&mut previous, &mut current);
        }
    }

    pub fn tube(&mut self, start: V, end: V, bottom: f32, top: f32, hex: u32, sides: usize) {
        let axis = normalize(sub(end, start));
        let across = normalize(cross(
            axis,
            if axis[1].abs() > 0.95 {
                [1., 0., 0.]
            } else {
                [0., 1., 0.]
            },
        ));
        let forward = cross(axis, across);
        let mut lower = Vec::with_capacity(sides);
        let mut upper = Vec::with_capacity(sides);
        let mut wall = Vec::with_capacity(sides);
        for side in 0..sides {
            let (sin, cos) = (TAU * side as f32 / sides as f32).sin_cos();
            let normal = add(scale(across, cos), scale(forward, sin));
            let from = add(start, scale(normal, bottom));
            let to = add(end, scale(normal, top));
            lower.push(from);
            upper.push(to);
            let light = shade(hex, normal);
            wall.push((
                self.vertex_n(from, normal, light),
                self.vertex_n(to, normal, light),
            ));
        }
        for side in 0..sides {
            let (low, high) = wall[side];
            let (next_low, next_high) = wall[(side + 1) % sides];
            if bottom > 0.0 {
                self.indices.extend_from_slice(&[low, next_low, high]);
            }
            if top > 0.0 {
                self.indices.extend_from_slice(&[high, next_low, next_high]);
            }
        }
        if bottom > 0.0 {
            self.face_n(&lower, scale(axis, -1.), shade(hex, scale(axis, -1.)));
        }
        if top > 0.0 {
            self.face_n(&upper, axis, shade(hex, axis));
        }
    }

    pub fn finish(self) -> Model {
        unsafe {
            let array = rl::rlLoadVertexArray();
            rl::rlEnableVertexArray(array);
            let vertices = rl::rlLoadVertexBuffer(
                self.vertices.as_ptr().cast(),
                std::mem::size_of_val(self.vertices.as_slice()) as i32,
                false,
            );
            let indices = rl::rlLoadVertexBufferElement(
                self.indices.as_ptr().cast(),
                std::mem::size_of_val(self.indices.as_slice()) as i32,
                false,
            );
            let result = Model {
                array,
                vertices,
                indices,
                count: self.indices.len() as i32,
            };
            result.bind_attributes();
            rl::rlDisableVertexArray();
            rl::rlDisableVertexBuffer();
            rl::rlDisableVertexBufferElement();
            result
        }
    }
}

pub struct Model {
    array: u32,
    vertices: u32,
    indices: u32,
    count: i32,
}

/// GPU-skinned static VBO mesh loaded from Blender-exported `.ssm` files.
pub struct SkinnedModel {
    array: u32,
    vertices: u32,
    indices: u32,
    count: i32,
    pub rest_bones: Vec<V>,
}

thread_local! {
    static MVP_LOCATION: Cell<i32> = const { Cell::new(-1) };
    static MODEL_LOCATION: Cell<i32> = const { Cell::new(-1) };
    static COUNTS: Cell<(i32, i32)> = const { Cell::new((0, 0)) };
}

pub fn counts() -> (i32, i32) {
    COUNTS.get()
}

pub fn compose_matrix(position: V, rotation: V, size: V) -> rl::Matrix {
    let [pitch, yaw, roll] = rotation.map(f32::to_radians);
    let (sin_x, cos_x) = pitch.sin_cos();
    let (sin_y, cos_y) = yaw.sin_cos();
    let (sin_z, cos_z) = roll.sin_cos();
    rl::Matrix {
        m0: cos_y * cos_z * size[0],
        m1: sin_z * size[0],
        m2: -sin_y * cos_z * size[0],
        m3: 0.,
        m4: (sin_y * sin_x - cos_y * sin_z * cos_x) * size[1],
        m5: cos_z * cos_x * size[1],
        m6: (cos_y * sin_x + sin_y * sin_z * cos_x) * size[1],
        m7: 0.,
        m8: (sin_y * cos_x + cos_y * sin_z * sin_x) * size[2],
        m9: -cos_z * sin_x * size[2],
        m10: (cos_y * cos_x - sin_y * sin_z * sin_x) * size[2],
        m11: 0.,
        m12: position[0],
        m13: position[1],
        m14: position[2],
        m15: 1.,
    }
}

/// Standard OpenGL column-major 4x4 matrix from translation + Euler XYZ (degrees).
pub fn mat4_trs(pos: V, rot_deg: V) -> [f32; 16] {
    let m = compose_matrix(pos, rot_deg, UNIT);
    [
        m.m0, m.m1, m.m2, m.m3, m.m4, m.m5, m.m6, m.m7, m.m8, m.m9, m.m10, m.m11, m.m12, m.m13,
        m.m14, m.m15,
    ]
}

pub fn mat4_translate(t: V) -> [f32; 16] {
    [
        1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0., t[0], t[1], t[2], 1.,
    ]
}

pub fn mat4_mul(a: [f32; 16], b: [f32; 16]) -> [f32; 16] {
    let mut r = [0.0f32; 16];
    for col in 0..4 {
        for row in 0..4 {
            r[col * 4 + row] = a[row] * b[col * 4]
                + a[4 + row] * b[col * 4 + 1]
                + a[8 + row] * b[col * 4 + 2]
                + a[12 + row] * b[col * 4 + 3];
        }
    }
    r
}

pub fn mat4_transform_point(m: [f32; 16], p: V) -> V {
    [
        m[0] * p[0] + m[4] * p[1] + m[8] * p[2] + m[12],
        m[1] * p[0] + m[5] * p[1] + m[9] * p[2] + m[13],
        m[2] * p[0] + m[6] * p[1] + m[10] * p[2] + m[14],
    ]
}

fn glsl_version() -> &'static str {
    use rl::rlGlVersion::*;
    let api = unsafe { rl::rlGetVersion() };
    if api == RL_OPENGL_ES_30 as i32 {
        "300 es"
    } else if api == RL_OPENGL_ES_20 as i32 {
        "100"
    } else {
        "330"
    }
}

struct Program {
    program: u32,
    mvp: i32,
    model: i32,
    diffuse: i32,
    sun_dir: i32,
    sun_color: i32,
    sky_color: i32,
    rim_color: i32,
    net_hit: i32,
    cam_pos: i32,
}

impl Program {
    fn new(vert_src: &str, fragment: Option<&str>) -> Self {
        unsafe {
            let version = glsl_version();
            let vertex = std::ffi::CString::new(format!("#version {version}\n{vert_src}")).unwrap();
            let fragment = fragment
                .map(|code| std::ffi::CString::new(format!("#version {version}\n{code}")).unwrap());
            let id = rl::rlLoadShaderProgram(
                vertex.as_ptr(),
                fragment.as_ref().map_or(ptr::null(), |code| code.as_ptr()),
            );
            let program = if id == 0 || id == rl::rlGetShaderIdDefault() {
                eprintln!("Using fallback projection shader");
                rl::rlGetShaderIdDefault()
            } else {
                id
            };
            Self {
                program,
                mvp: rl::rlGetLocationUniform(program, c"mvp".as_ptr()),
                model: rl::rlGetLocationUniform(program, c"uModel".as_ptr()),
                diffuse: rl::rlGetLocationUniform(program, c"colDiffuse".as_ptr()),
                sun_dir: rl::rlGetLocationUniform(program, c"uSunDir".as_ptr()),
                sun_color: rl::rlGetLocationUniform(program, c"uSunColor".as_ptr()),
                sky_color: rl::rlGetLocationUniform(program, c"uSkyColor".as_ptr()),
                rim_color: rl::rlGetLocationUniform(program, c"uRimColor".as_ptr()),
                net_hit: rl::rlGetLocationUniform(program, c"uNetHit".as_ptr()),
                cam_pos: rl::rlGetLocationUniform(program, c"uCamPos".as_ptr()),
            }
        }
    }

    fn set_vec4(loc: i32, v: [f32; 4]) {
        if loc >= 0 {
            unsafe {
                rl::rlSetUniform(
                    loc,
                    v.as_ptr().cast(),
                    rl::rlShaderUniformDataType::RL_SHADER_UNIFORM_VEC4 as i32,
                    1,
                );
            }
        }
    }

    fn set_vec3(loc: i32, v: [f32; 3]) {
        if loc >= 0 {
            unsafe {
                rl::rlSetUniform(
                    loc,
                    v.as_ptr().cast(),
                    rl::rlShaderUniformDataType::RL_SHADER_UNIFORM_VEC3 as i32,
                    1,
                );
            }
        }
    }

    fn bind(&self) {
        MVP_LOCATION.set(self.mvp);
        MODEL_LOCATION.set(self.model);
        unsafe {
            rl::rlEnableShader(self.program);
            rl::rlActiveTextureSlot(0);
            rl::rlEnableTexture(rl::rlGetTextureIdDefault());
            Self::set_vec4(self.diffuse, [1.0; 4]);
        }
    }
}

impl Drop for Program {
    fn drop(&mut self) {
        unsafe {
            if self.program != rl::rlGetShaderIdDefault() {
                rl::rlUnloadShaderProgram(self.program);
            }
        }
    }
}

pub struct MeshShader {
    scene: Program,
    face: Program,
    skin: Program,
    landmarks: i32,
    emotion: i32,
    face_extra: i32,
    skin_vp: i32,
    skin_bones: i32,
    pub skin_bones_attr: i32,
    sun_dir: [f32; 4],
    sun_col: [f32; 4],
    sky_col: [f32; 4],
    rim_col: [f32; 4],
    cam_pos: [f32; 3],
}

impl MeshShader {
    pub fn new() -> Self {
        let scene = Program::new(include_str!("project.vert"), None);
        let face = Program::new(
            include_str!("project.vert"),
            Some(include_str!("expression.frag")),
        );
        let skin = Program::new(include_str!("skin.vert"), None);
        let (landmarks, emotion, face_extra, skin_vp, skin_bones, skin_bones_attr) = unsafe {
            (
                rl::rlGetLocationUniform(face.program, c"landmarks".as_ptr()),
                rl::rlGetLocationUniform(face.program, c"pose".as_ptr()),
                rl::rlGetLocationUniform(face.program, c"faceExtra".as_ptr()),
                rl::rlGetLocationUniform(skin.program, c"uViewProj".as_ptr()),
                rl::rlGetLocationUniform(skin.program, c"uBones".as_ptr()),
                rl::rlGetLocationAttrib(skin.program, c"vertexBones".as_ptr()),
            )
        };
        Self {
            scene,
            face,
            skin,
            landmarks,
            emotion,
            face_extra,
            skin_vp,
            skin_bones,
            skin_bones_attr,
            sun_dir: [-0.42, 0.80, 0.42, 0.0],
            sun_col: [1.05, 1.03, 0.98, 0.25],
            sky_col: [0.85, 0.94, 1.0, 0.0],
            rim_col: [1.0, 0.98, 0.88, 0.0],
            cam_pos: [0.0, 12.0, 20.0],
        }
    }

    pub fn begin(&mut self, camera: rl::Camera3D, near: f64, court: Court, time: f32) {
        COUNTS.set((0, 0));
        let spec = court.info();
        let sd = normalize(spec.sun_dir);
        self.sun_dir = [sd[0], sd[1], sd[2], 0.0];
        self.sun_col = [spec.sun_tint[0], spec.sun_tint[1], spec.sun_tint[2], 0.26];
        self.sky_col = [spec.sky_fill[0], spec.sky_fill[1], spec.sky_fill[2], time];
        self.rim_col = [spec.rim_tint[0], spec.rim_tint[1], spec.rim_tint[2], 0.0];
        self.cam_pos = [camera.position.x, camera.position.y, camera.position.z];
        unsafe {
            rl::rlSetClipPlanes(near, 205.);
            rl::BeginMode3D(camera);
            rl::rlDisableBackfaceCulling();
            rl::rlDisableColorBlend();
        }
        self.bind_scene(false, 0.0, [0.0; 4]);
    }

    pub fn bind_scene(&self, lit: bool, wind_amp: f32, net_hit: [f32; 4]) {
        self.scene.bind();
        Program::set_vec4(
            self.scene.sun_dir,
            [
                self.sun_dir[0],
                self.sun_dir[1],
                self.sun_dir[2],
                if lit { 1.0 } else { 0.0 },
            ],
        );
        Program::set_vec4(self.scene.sun_color, self.sun_col);
        Program::set_vec4(self.scene.sky_color, self.sky_col);
        Program::set_vec4(
            self.scene.rim_color,
            [self.rim_col[0], self.rim_col[1], self.rim_col[2], wind_amp],
        );
        Program::set_vec4(self.scene.net_hit, net_hit);
        Program::set_vec3(self.scene.cam_pos, self.cam_pos);
    }

    pub fn bind_skin(
        &self,
        model: rl::Matrix,
        bones: &[[f32; 16]],
        rim_hex: Option<u32>,
        glow: f32,
    ) {
        self.skin.bind();
        unsafe {
            let vp = rl::MatrixMultiply(rl::rlGetMatrixModelview(), rl::rlGetMatrixProjection());
            if self.skin_vp >= 0 {
                rl::rlSetUniformMatrix(self.skin_vp, vp);
            }
            if self.skin.model >= 0 {
                rl::rlSetUniformMatrix(self.skin.model, model);
            }
            if self.skin_bones >= 0 && !bones.is_empty() {
                // Pack 18 column-major 4x4 matrices into 54 affine 3x4 vec4 rows.
                // 100% immune to Desktop GL vs GLES matrix transpose differences!
                let mut rows = [[0.0f32; 4]; 54];
                for i in 0..18 {
                    let b = bones.get(i).copied().unwrap_or([
                        1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1.,
                    ]);
                    rows[i * 3] = [b[0], b[4], b[8], b[12]];
                    rows[i * 3 + 1] = [b[1], b[5], b[9], b[13]];
                    rows[i * 3 + 2] = [b[2], b[6], b[10], b[14]];
                }
                rl::rlSetUniform(
                    self.skin_bones,
                    rows.as_ptr().cast(),
                    rl::rlShaderUniformDataType::RL_SHADER_UNIFORM_VEC4 as i32,
                    54,
                );
            }
        }
        Program::set_vec4(
            self.skin.sun_dir,
            [self.sun_dir[0], self.sun_dir[1], self.sun_dir[2], 1.0],
        );
        Program::set_vec4(
            self.skin.sun_color,
            [self.sun_col[0], self.sun_col[1], self.sun_col[2], 0.30],
        );
        Program::set_vec4(self.skin.sky_color, self.sky_col);
        let rim = if let Some(hex) = rim_hex {
            let c = color(hex);
            [
                c.r as f32 / 255.0,
                c.g as f32 / 255.0,
                c.b as f32 / 255.0,
                glow,
            ]
        } else {
            [self.rim_col[0], self.rim_col[1], self.rim_col[2], glow]
        };
        Program::set_vec4(self.skin.rim_color, rim);
        Program::set_vec3(self.skin.cam_pos, self.cam_pos);
    }

    pub fn expression(&self, landmarks: [f32; 4], pose: [f32; 4], extra: [f32; 4]) {
        self.face.bind();
        Program::set_vec4(
            self.face.sun_dir,
            [self.sun_dir[0], self.sun_dir[1], self.sun_dir[2], 0.0],
        );
        Program::set_vec4(self.landmarks, landmarks);
        Program::set_vec4(self.emotion, pose);
        Program::set_vec4(self.face_extra, extra);
    }

    pub fn restore(&self) {
        self.bind_scene(false, 0.0, [0.0; 4]);
    }
}

pub fn end() {
    unsafe {
        rl::rlDisableVertexArray();
        rl::rlDisableVertexBuffer();
        rl::rlDisableVertexBufferElement();
        rl::rlDisableShader();
        rl::rlDisableTexture();
        rl::rlEnableColorBlend();
        rl::rlEnableBackfaceCulling();
        rl::EndMode3D();
    }
}

impl Model {
    unsafe fn bind_attributes(&self) {
        // Fixed locations bound by rlLoadShaderProgram (glBindAttribLocation) for every program.
        let position = rl::RL_DEFAULT_SHADER_ATTRIB_LOCATION_POSITION;
        let texcoord = rl::RL_DEFAULT_SHADER_ATTRIB_LOCATION_TEXCOORD;
        let normal = rl::RL_DEFAULT_SHADER_ATTRIB_LOCATION_NORMAL;
        let tint = rl::RL_DEFAULT_SHADER_ATTRIB_LOCATION_COLOR;
        let stride = std::mem::size_of::<Vertex>() as i32;
        rl::rlEnableVertexBuffer(self.vertices);
        rl::rlSetVertexAttribute(position, 3, 0x1406, false, stride, 0); // GL_FLOAT
        rl::rlEnableVertexAttribute(position);
        rl::rlSetVertexAttribute(normal, 3, 0x1400, true, stride, 12); // GL_BYTE normalized
        rl::rlEnableVertexAttribute(normal);
        rl::rlSetVertexAttribute(tint, 4, 0x1401, true, stride, 16); // GL_UNSIGNED_BYTE
        rl::rlEnableVertexAttribute(tint);
        rl::rlSetVertexAttribute(texcoord, 2, 0x1403, true, stride, 20); // GL_UNSIGNED_SHORT
        rl::rlEnableVertexAttribute(texcoord);
        rl::rlEnableVertexBufferElement(self.indices);
    }

    pub fn draw(&self, position: V, rotation: V, size: V) {
        self.draw_matrix(compose_matrix(position, rotation, size));
    }

    pub fn draw_matrix(&self, model: rl::Matrix) {
        unsafe {
            let view = rl::MatrixMultiply(model, rl::rlGetMatrixModelview());
            let mvp = rl::MatrixMultiply(view, rl::rlGetMatrixProjection());
            rl::rlSetUniformMatrix(MVP_LOCATION.get(), mvp);
            let mloc = MODEL_LOCATION.get();
            if mloc >= 0 {
                rl::rlSetUniformMatrix(mloc, model);
            }
            if !rl::rlEnableVertexArray(self.array) {
                self.bind_attributes();
            }
            rl::rlDrawVertexArrayElements(0, self.count, ptr::null());
        }
        let (draws, triangles) = counts();
        COUNTS.set((draws + 1, triangles + self.count / 3));
    }
}

impl Drop for Model {
    fn drop(&mut self) {
        unsafe {
            rl::rlUnloadVertexArray(self.array);
            rl::rlUnloadVertexBuffer(self.vertices);
            rl::rlUnloadVertexBuffer(self.indices);
        }
    }
}

impl SkinnedModel {
    pub fn load(path: impl AsRef<Path>, bones_attr_loc: i32) -> Self {
        let bytes = std::fs::read(path.as_ref()).expect("missing .ssm model file");
        assert!(
            bytes.len() >= 16 && &bytes[0..4] == b"SSM1",
            "bad .ssm header"
        );
        let vcount = u32::from_le_bytes(bytes[4..8].try_into().unwrap()) as usize;
        let icount = u32::from_le_bytes(bytes[8..12].try_into().unwrap()) as usize;
        let bcount = u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;
        let mut pos = 16;
        let mut rest_bones = Vec::with_capacity(bcount);
        for _ in 0..bcount {
            let x = f32::from_le_bytes(bytes[pos..pos + 4].try_into().unwrap());
            let y = f32::from_le_bytes(bytes[pos + 4..pos + 8].try_into().unwrap());
            let z = f32::from_le_bytes(bytes[pos + 8..pos + 12].try_into().unwrap());
            rest_bones.push([x, y, z]);
            pos += 12;
        }
        let mut verts = Vec::with_capacity(vcount);
        for _ in 0..vcount {
            let x = f32::from_le_bytes(bytes[pos..pos + 4].try_into().unwrap());
            let y = f32::from_le_bytes(bytes[pos + 4..pos + 8].try_into().unwrap());
            let z = f32::from_le_bytes(bytes[pos + 8..pos + 12].try_into().unwrap());
            let normal = [
                bytes[pos + 12] as i8,
                bytes[pos + 13] as i8,
                bytes[pos + 14] as i8,
                bytes[pos + 15] as i8,
            ];
            let tint = [
                bytes[pos + 16],
                bytes[pos + 17],
                bytes[pos + 18],
                bytes[pos + 19],
            ];
            let bones = [
                bytes[pos + 20],
                bytes[pos + 21],
                bytes[pos + 22],
                bytes[pos + 23],
            ];
            verts.push(SkinVertex {
                position: [x, y, z],
                normal,
                tint,
                bones,
            });
            pos += 24;
        }
        let mut indices = Vec::with_capacity(icount);
        for _ in 0..icount {
            indices.push(u16::from_le_bytes(bytes[pos..pos + 2].try_into().unwrap()));
            pos += 2;
        }
        unsafe {
            let array = rl::rlLoadVertexArray();
            rl::rlEnableVertexArray(array);
            let vertices = rl::rlLoadVertexBuffer(
                verts.as_ptr().cast(),
                std::mem::size_of_val(verts.as_slice()) as i32,
                false,
            );
            let ibo = rl::rlLoadVertexBufferElement(
                indices.as_ptr().cast(),
                std::mem::size_of_val(indices.as_slice()) as i32,
                false,
            );
            let result = Self {
                array,
                vertices,
                indices: ibo,
                count: indices.len() as i32,
                rest_bones,
            };
            result.bind_attributes(bones_attr_loc);
            rl::rlDisableVertexArray();
            rl::rlDisableVertexBuffer();
            rl::rlDisableVertexBufferElement();
            result
        }
    }

    unsafe fn bind_attributes(&self, bones_attr_loc: i32) {
        let position = rl::RL_DEFAULT_SHADER_ATTRIB_LOCATION_POSITION;
        let normal = rl::RL_DEFAULT_SHADER_ATTRIB_LOCATION_NORMAL;
        let tint = rl::RL_DEFAULT_SHADER_ATTRIB_LOCATION_COLOR;
        let stride = std::mem::size_of::<SkinVertex>() as i32;
        rl::rlEnableVertexBuffer(self.vertices);
        rl::rlSetVertexAttribute(position, 3, 0x1406, false, stride, 0);
        rl::rlEnableVertexAttribute(position);
        rl::rlSetVertexAttribute(normal, 3, 0x1400, true, stride, 12);
        rl::rlEnableVertexAttribute(normal);
        rl::rlSetVertexAttribute(tint, 4, 0x1401, true, stride, 16);
        rl::rlEnableVertexAttribute(tint);
        if bones_attr_loc >= 0 {
            // Unnormalized u8x4 -> float 0..255 in shader!
            rl::rlSetVertexAttribute(bones_attr_loc as u32, 4, 0x1401, false, stride, 20);
            rl::rlEnableVertexAttribute(bones_attr_loc as u32);
        }
        rl::rlEnableVertexBufferElement(self.indices);
    }

    pub fn draw(&self, bones_attr_loc: i32) {
        unsafe {
            if !rl::rlEnableVertexArray(self.array) {
                self.bind_attributes(bones_attr_loc);
            }
            rl::rlDrawVertexArrayElements(0, self.count, ptr::null());
        }
        let (draws, triangles) = counts();
        COUNTS.set((draws + 1, triangles + self.count / 3));
    }
}

impl Drop for SkinnedModel {
    fn drop(&mut self) {
        unsafe {
            rl::rlUnloadVertexArray(self.array);
            rl::rlUnloadVertexBuffer(self.vertices);
            rl::rlUnloadVertexBuffer(self.indices);
        }
    }
}

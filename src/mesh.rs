use raylib_sys as rl;
use std::{
    cell::Cell,
    collections::HashMap,
    f32::consts::{PI, TAU},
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

fn cross(left: V, right: V) -> V {
    [
        left[1] * right[2] - left[2] * right[1],
        left[2] * right[0] - left[0] * right[2],
        left[0] * right[1] - left[1] * right[0],
    ]
}

fn normalize(value: V) -> V {
    let length = value.iter().map(|part| part * part).sum::<f32>().sqrt();
    scale(value, length.max(0.000001).recip())
}

pub fn color(hex: u32) -> rl::Color {
    let [_, r, g, b] = hex.to_be_bytes();
    rl::Color { r, g, b, a: 255 }
}

fn shade(hex: u32, [nx, ny, nz]: V) -> u32 {
    let light = (-0.46 * nx + 0.78 * ny + 0.42 * nz).max(0.0);
    let sky = ny * 0.1 + 0.84;
    let highlight = (light - 0.78).max(0.0) * 66.0;
    let base = color(hex);
    u32::from_be_bytes([
        0,
        (base.r as f32 * (sky + 0.24 * light - 0.075) + highlight) as u8,
        (base.g as f32 * (sky + 0.20 * light - 0.025) + highlight) as u8,
        (base.b as f32 * (sky + 0.14 * light + 0.03) + highlight + 5.0) as u8,
    ])
}

#[repr(C)]
struct Vertex {
    position: V,
    tint: [u8; 4],
    uv: [u16; 2],
}

#[derive(Default)]
pub struct Builder {
    vertices: Vec<Vertex>,
    indices: Vec<u16>,
    lookup: HashMap<[u32; 5], u16>,
}

impl Builder {
    pub fn new() -> Self {
        Self::default()
    }

    fn vertex(&mut self, position: V, hex: u32) -> u16 {
        self.texel(position, hex, [0; 2])
    }

    fn texel(&mut self, position: V, hex: u32, uv: [u16; 2]) -> u16 {
        let [px, py, pz] = position.map(f32::to_bits);
        let address = (uv[0] as u32) << 16 | uv[1] as u32;
        *self
            .lookup
            .entry([px, py, pz, hex, address])
            .or_insert_with(|| {
                let index =
                    u16::try_from(self.vertices.len()).expect("16-bit mesh capacity exceeded");
                let [_, red, green, blue] = hex.to_be_bytes();
                self.vertices.push(Vertex {
                    position,
                    tint: [red, green, blue, 255],
                    uv,
                });
                index
            })
    }

    fn face(&mut self, points: &[V], hex: u32) {
        let first = self.vertex(points[0], hex);
        let mut last = self.vertex(points[1], hex);
        for &point in &points[2..] {
            let index = self.vertex(point, hex);
            self.indices.extend_from_slice(&[first, last, index]);
            last = index;
        }
    }

    pub fn tri(&mut self, first: V, second: V, third: V, hex: u32) {
        let normal = normalize(cross(sub(second, first), sub(third, first)));
        self.face(&[first, second, third], shade(hex, normal));
    }

    pub fn quad(&mut self, first: V, second: V, third: V, fourth: V, hex: u32) {
        let normal = normalize(cross(sub(second, first), sub(third, first)));
        self.face(&[first, second, third, fourth], shade(hex, normal));
    }

    pub fn flat(&mut self, first: V, second: V, third: V, fourth: V, hex: u32) {
        self.face(&[first, second, third, fourth], hex);
    }

    pub fn painted(&mut self, corners: [(V, u32); 4]) {
        let [a, b, c, d] = corners.map(|(position, tint)| self.vertex(position, tint));
        self.indices.extend_from_slice(&[a, b, c, a, c, d]);
    }

    pub fn surface(&mut self, corners: [(V, u32, [f32; 2]); 4]) {
        let [a, b, c, d] = corners.map(|(pos, color, uv)| {
            self.texel(pos, color, uv.map(|v| (v * 65535.).round() as u16))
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
                *index = self.vertex(position, shade(hex, normal));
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
            wall.push((self.vertex(from, light), self.vertex(to, light)));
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
            self.face(&lower, shade(hex, scale(axis, -1.)));
        }
        if top > 0.0 {
            self.face(&upper, shade(hex, axis));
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

thread_local! {
    static MVP_LOCATION: Cell<i32> = const {Cell::new(-1)};
    static COUNTS: Cell<(i32,i32)> = const {Cell::new((0,0))};
}

pub fn counts() -> (i32, i32) {
    COUNTS.get()
}

struct Program {
    program: u32,
    mvp: i32,
    diffuse: i32,
}

impl Program {
    fn new(fragment: Option<&str>) -> Self {
        use rl::rlGlVersion::*;
        unsafe {
            let api = rl::rlGetVersion();
            let version = if api == RL_OPENGL_ES_30 as i32 {
                "300 es"
            } else if api == RL_OPENGL_ES_20 as i32 {
                "100"
            } else {
                "330"
            };
            let vertex = std::ffi::CString::new(format!(
                "#version {version}\n{}",
                include_str!("project.vert")
            ))
            .unwrap();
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
            let mvp = rl::rlGetLocationUniform(program, c"mvp".as_ptr());
            let diffuse = rl::rlGetLocationUniform(program, c"colDiffuse".as_ptr());
            Self {
                program,
                mvp,
                diffuse,
            }
        }
    }

    fn bind(&self) {
        MVP_LOCATION.set(self.mvp);
        unsafe {
            rl::rlEnableShader(self.program);
            rl::rlActiveTextureSlot(0);
            rl::rlEnableTexture(rl::rlGetTextureIdDefault());
            let white = [1.0f32; 4];
            rl::rlSetUniform(
                self.diffuse,
                white.as_ptr().cast(),
                rl::rlShaderUniformDataType::RL_SHADER_UNIFORM_VEC4 as i32,
                1,
            );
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
    landmarks: i32,
    emotion: i32,
}

impl MeshShader {
    pub fn new() -> Self {
        let scene = Program::new(None);
        let face = Program::new(Some(include_str!("expression.frag")));
        let (landmarks, emotion) = unsafe {
            (
                rl::rlGetLocationUniform(face.program, c"landmarks".as_ptr()),
                rl::rlGetLocationUniform(face.program, c"pose".as_ptr()),
            )
        };
        Self {
            scene,
            face,
            landmarks,
            emotion,
        }
    }
    pub fn begin(&self, camera: rl::Camera3D, near: f64) {
        COUNTS.set((0, 0));
        unsafe {
            rl::rlSetClipPlanes(near, 192.);
            rl::BeginMode3D(camera);
            rl::rlDisableBackfaceCulling();
            rl::rlDisableColorBlend();
        }
        self.scene.bind();
    }
    pub fn expression(&self, landmarks: [f32; 4], pose: [f32; 4]) {
        self.face.bind();
        for (slot, uniform) in [(self.landmarks, landmarks), (self.emotion, pose)] {
            if slot >= 0 {
                unsafe {
                    rl::rlSetUniform(
                        slot,
                        uniform.as_ptr().cast(),
                        rl::rlShaderUniformDataType::RL_SHADER_UNIFORM_VEC4 as i32,
                        1,
                    );
                }
            }
        }
    }
    pub fn restore(&self) {
        self.scene.bind();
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
        let locations = rl::rlGetShaderLocsDefault();
        let position = *locations as u32;
        let texcoord = *locations.add(1) as u32;
        let tint = *locations.add(5) as u32;
        let stride = std::mem::size_of::<Vertex>() as i32;
        rl::rlEnableVertexBuffer(self.vertices);
        rl::rlSetVertexAttribute(position, 3, 0x1406, false, stride, 0);
        rl::rlEnableVertexAttribute(position);
        rl::rlSetVertexAttribute(tint, 4, 0x1401, true, stride, 12);
        rl::rlEnableVertexAttribute(tint);
        rl::rlSetVertexAttribute(texcoord, 2, 0x1403, true, stride, 16);
        rl::rlEnableVertexAttribute(texcoord);
        rl::rlEnableVertexBufferElement(self.indices);
    }

    pub fn draw(&self, position: V, rotation: V, size: V) {
        let [pitch, yaw, roll] = rotation.map(f32::to_radians);
        let (sin_x, cos_x) = pitch.sin_cos();
        let (sin_y, cos_y) = yaw.sin_cos();
        let (sin_z, cos_z) = roll.sin_cos();
        let model = rl::Matrix {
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
        };
        unsafe {
            let view = rl::MatrixMultiply(model, rl::rlGetMatrixModelview());
            let mvp = rl::MatrixMultiply(view, rl::rlGetMatrixProjection());
            rl::rlSetUniformMatrix(MVP_LOCATION.get(), mvp);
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

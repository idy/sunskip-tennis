"""Build optimized low-poly rigged 3D character bodies and 8 signature racquets in Blender 4.5.

Run:
  .local/bin/Blender.app/Contents/MacOS/Blender -b --factory-startup --python-exit-code 1 -P scripts/build_models.py

Outputs compact binary `.ssm` (Sunskip Skinned Mesh) files into `assets/models/`:
- `body_{rin,mio,kai,sora,arashi,gan,shio,sol}.ssm` (continuous 18-bone skinned bodies, ~1,100-1,350 tris, 1 draw!)
- `racquet_{0..7}.ssm` (8 distinct signature racquet silhouettes, ~220-280 tris each, 1 draw!)
"""

import math
import os
import struct
from pathlib import Path

import bmesh
import bpy
from mathutils import Matrix, Vector

ROOT = Path(__file__).resolve().parents[1]
OUT_DIR = ROOT / "assets" / "models"
OUT_DIR.mkdir(parents=True, exist_ok=True)

# 18-bone skeleton rest positions in Sunskip Y-up meters (matches cast.rs proportions: hip=0.85, neck=1.40)
# Bone indices:
#  0: Root       (0.0, 0.0, 0.0)
#  1: Hips       (0.0, 0.85, 0.0)
#  2: Spine      (0.0, 1.03, 0.0)
#  3: Chest      (0.0, 1.24, 0.0)
#  4: Neck       (0.0, 1.40, 0.0)
#  5: L_Thigh    (-0.115, 0.85, 0.0)
#  6: L_Shin     (-0.115, 0.46, 0.04)
#  7: L_Foot     (-0.115, 0.14, 0.0)
#  8: R_Thigh    (0.115, 0.85, 0.0)
#  9: R_Shin     (0.115, 0.46, 0.04)
# 10: R_Foot     (0.115, 0.14, 0.0)
# 11: L_UpperArm (-0.235, 1.26, 0.0)
# 12: L_Forearm  (-0.510, 1.26, 0.0)
# 13: L_Hand     (-0.790, 1.26, 0.0)
# 14: R_UpperArm (0.235, 1.26, 0.0)
# 15: R_Forearm  (0.510, 1.26, 0.0)
# 16: R_Hand     (0.790, 1.26, 0.0)
# 17: Skirt/Tail (0.0, 0.88, 0.0)

REST_BONES = [
    (0.0, 0.0, 0.0),
    (0.0, 0.85, 0.0),
    (0.0, 1.03, 0.0),
    (0.0, 1.24, 0.0),
    (0.0, 1.40, 0.0),
    (-0.115, 0.85, 0.0),
    (-0.115, 0.46, 0.04),
    (-0.115, 0.14, 0.0),
    (0.115, 0.85, 0.0),
    (0.115, 0.46, 0.04),
    (0.115, 0.14, 0.0),
    (-0.235, 1.26, 0.0),
    (-0.510, 1.26, 0.0),
    (-0.790, 1.26, 0.0),
    (0.235, 1.26, 0.0),
    (0.510, 1.26, 0.0),
    (0.790, 1.26, 0.0),
    (0.0, 0.88, 0.0),
]

WHITE = 0xFFFDF9


def hex_rgba(c):
    return ((c >> 16) & 255, (c >> 8) & 255, c & 255, 255)


def clear_scene():
    bpy.ops.wm.read_factory_settings(use_empty=True)


class MeshAcc:
    """Builds clean triangulated meshes via Blender bmesh, computes smooth normals, and writes .ssm."""

    def __init__(self):
        self.bm = bmesh.new()
        self.col_layer = self.bm.loops.layers.color.new("Col")
        self.b0_layer = self.bm.verts.layers.int.new("b0")
        self.b1_layer = self.bm.verts.layers.int.new("b1")
        self.w0_layer = self.bm.verts.layers.int.new("w0")

    def add_vert(self, pos, b0=0, b1=0, w0=255):
        v = self.bm.verts.new((pos[0], pos[1], pos[2]))
        v[self.b0_layer] = int(b0)
        v[self.b1_layer] = int(b1)
        v[self.w0_layer] = max(0, min(255, int(w0)))
        return v

    def add_quad(self, v0, v1, v2, v3, color_hex):
        rgba = tuple(c / 255.0 for c in hex_rgba(color_hex))
        try:
            f = self.bm.faces.new((v0, v1, v2, v3))
            f.smooth = True
            for loop in f.loops:
                loop[self.col_layer] = rgba
        except ValueError:
            pass

    def add_tri(self, v0, v1, v2, color_hex):
        rgba = tuple(c / 255.0 for c in hex_rgba(color_hex))
        try:
            f = self.bm.faces.new((v0, v1, v2))
            f.smooth = True
            for loop in f.loops:
                loop[self.col_layer] = rgba
        except ValueError:
            pass

    def add_loft(self, rings, segs=12, axis="y"):
        """rings: list of (coord, rx, rz, shift_z, shift_x, color_hex, b0, b1, w0)"""
        ring_verts = []
        for (c, rx, rz, sz, sx, col, b0, b1, w0) in rings:
            if rx <= 1e-4 and rz <= 1e-4:
                pos = (sx, c, sz) if axis == "y" else (c, sx, sz)
                v = self.add_vert(pos, b0, b1, w0)
                ring_verts.append(([v] * segs, col))
            else:
                vs = []
                for i in range(segs):
                    ang = i * math.tau / segs
                    sa, ca = math.sin(ang), math.cos(ang)
                    if axis == "y":
                        pos = (sx + rx * sa, c, sz + rz * ca)
                    else:
                        pos = (c, sx - rx * sa, sz + rz * ca)
                    vs.append(self.add_vert(pos, b0, b1, w0))
                ring_verts.append((vs, col))
        for r in range(len(ring_verts) - 1):
            v_a, col_a = ring_verts[r]
            v_b, _ = ring_verts[r + 1]
            for i in range(segs):
                ni = (i + 1) % segs
                a0, a1 = v_a[i], v_a[ni]
                b0v, b1v = v_b[i], v_b[ni]
                if a0 == a1 and b0v != b1v:
                    self.add_tri(a0, b1v, b0v, col_a)
                elif b0v == b1v and a0 != a1:
                    self.add_tri(a0, a1, b0v, col_a)
                elif a0 != a1 and b0v != b1v:
                    self.add_quad(a0, a1, b1v, b0v, col_a)

    def add_sphere(self, center, radii, color_hex, b0, b1=0, w0=255, segs=8, rings=5):
        cx, cy, cz = center
        rx, ry, rz = radii
        ring_list = []
        for r in range(rings + 1):
            phi = math.pi * (r / rings - 0.5)
            sp, cp = math.sin(phi), math.cos(phi)
            ring_list.append((cy + ry * sp, rx * cp, rz * cp, cz, cx, color_hex, b0, b1, w0))
        self.add_loft(ring_list, segs=segs, axis="y")

    def add_tube(self, p0, p1, r0, r1, color_hex, b0, b1=0, w0=255, segs=6):
        v0 = Vector(p0)
        v1 = Vector(p1)
        d = v1 - v0
        if d.length < 1e-5:
            return
        axis = d.normalized()
        up = Vector((1, 0, 0)) if abs(axis.y) > 0.92 else Vector((0, 1, 0))
        right = axis.cross(up).normalized()
        fwd = axis.cross(right).normalized()
        r_a, r_b = [], []
        for i in range(segs):
            ang = i * math.tau / segs
            n = right * math.cos(ang) + fwd * math.sin(ang)
            r_a.append(self.add_vert(v0 + n * r0, b0, b1, w0))
            r_b.append(self.add_vert(v1 + n * r1, b0, b1, w0))
        for i in range(segs):
            ni = (i + 1) % segs
            self.add_quad(r_a[i], r_a[ni], r_b[ni], r_b[i], color_hex)

    def add_box(self, center, size, color_hex, b0, b1=0, w0=255):
        cx, cy, cz = center
        sx, sy, sz = size[0] * 0.5, size[1] * 0.5, size[2] * 0.5
        pts = [
            self.add_vert((cx + (sx if i & 1 else -sx), cy + (sy if i & 2 else -sy), cz + (sz if i & 4 else -sz)), b0, b1, w0)
            for i in range(8)
        ]
        for face in [(0, 2, 3, 1), (4, 5, 7, 6), (0, 4, 6, 2), (1, 3, 7, 5), (0, 1, 5, 4), (2, 6, 7, 3)]:
            self.add_quad(pts[face[0]], pts[face[1]], pts[face[2]], pts[face[3]], color_hex)

    def export_ssm(self, path: Path, rest_bones):
        # Use Blender's triangulation & normal calculation!
        bmesh.ops.triangulate(self.bm, faces=self.bm.faces[:])
        self.bm.normal_update()

        mesh_data = bpy.data.meshes.new("tmp_export")
        self.bm.to_mesh(mesh_data)
        mesh_data.update()

        # Build deduplicated indexed vertex buffer preserving sharp color boundaries
        # while keeping smooth normals across same-color organic joints!
        verts_out = []
        indices_out = []
        lookup = {}

        # Copy bone attributes per vertex index from bmesh
        self.bm.verts.ensure_lookup_table()
        vert_bones = [
            (v[self.b0_layer], v[self.b1_layer], v[self.w0_layer])
            for v in self.bm.verts
        ]
        col_attr = mesh_data.color_attributes.get("Col")

        for poly in mesh_data.polygons:
            if len(poly.loop_indices) != 3:
                continue
            tri_idx = []
            for li in poly.loop_indices:
                vi = mesh_data.loops[li].vertex_index
                co = mesh_data.vertices[vi].co
                no = mesh_data.vertices[vi].normal
                if no.length < 1e-4:
                    no = poly.normal
                no = no.normalized()
                if col_attr:
                    c = col_attr.data[li].color
                    rgba = (
                        max(0, min(255, int(round(c[0] * 255)))),
                        max(0, min(255, int(round(c[1] * 255)))),
                        max(0, min(255, int(round(c[2] * 255)))),
                        255,
                    )
                else:
                    rgba = (255, 255, 255, 255)
                b0, b1, w0 = vert_bones[vi]
                w1 = 255 - w0
                nx = max(-127, min(127, int(round(no.x * 127))))
                ny = max(-127, min(127, int(round(no.y * 127))))
                nz = max(-127, min(127, int(round(no.z * 127))))
                key = (
                    round(co.x, 4),
                    round(co.y, 4),
                    round(co.z, 4),
                    nx,
                    ny,
                    nz,
                    rgba,
                    b0,
                    b1,
                    w0,
                )
                idx = lookup.get(key)
                if idx is None:
                    idx = len(verts_out)
                    assert idx < 65535, f"Mesh exceeded u16 vertices: {path}"
                    lookup[key] = idx
                    verts_out.append((co.x, co.y, co.z, nx, ny, nz, 0, rgba[0], rgba[1], rgba[2], rgba[3], b0, b1, w0, w1))
                tri_idx.append(idx)
            indices_out.extend(tri_idx)

        bpy.data.meshes.remove(mesh_data)
        self.bm.free()

        # Write compact binary SSM1 format:
        # Header: "SSM1" (4s) + vert_count (u32) + idx_count (u32) + bone_count (u32)
        # Rest bones: bone_count * 3 floats
        # Vertices: 24 bytes each: <3f 4b 4B 4B
        # Indices: idx_count * u16
        with path.open("wb") as f:
            f.write(struct.pack("<4sIII", b"SSM1", len(verts_out), len(indices_out), len(rest_bones)))
            for bx, by, bz in rest_bones:
                f.write(struct.pack("<3f", bx, by, bz))
            for v in verts_out:
                f.write(struct.pack("<3f4b4B4B", *v))
            f.write(struct.pack(f"<{len(indices_out)}H", *indices_out))
        print(f"Exported {path.name}: {len(verts_out)} verts, {len(indices_out)//3} tris, {path.stat().st_size} bytes")


CHARACTERS = [
    # (key, skin, jersey, chest, shorts, accent, skirt, style)
    ("rin",    0xFFDCC4, 0x00BAA9, 0x00BAA9, 0x114968, 0xFFDC32, WHITE,    "skirt_bolt"),
    ("mio",    0xFFE0C8, 0xFF4085, 0xFF78A0, 0x931B5C, 0xFFBC49, 0xFF498E, "skirt_chevron"),
    ("kai",    0xF39F70, 0x8146EA, 0x5427BF, 0x311D68, 0xFFCE2A, None,     "shorts_sash"),
    ("sora",   0xFFE0C8, 0xACF12E, 0x142F62, 0x142F62, 0x03C9E2, None,     "shorts_chevron"),
    ("arashi", 0xFFE0C6, 0x1C7ED6, 0x102F57, 0x162742, 0x4EF7FF, None,     "shorts_scarf"),
    ("gan",    0xDF9462, 0xD95F2B, 0x1A3B5C, 0x18304A, 0xFFD147, None,     "defender"),
    ("shio",   0xFFE2CC, 0x154C9E, WHITE,    0x0E2854, 0xFFD54F, 0x164488, "skirt_cape"),
    ("sol",    0xFFF3D1, 0x2699E6, 0xFFF8E6, 0x1A5CA8, 0xFFC414, None,     "mascot"),
]


def build_humanoid_body(spec):
    key, skin, jersey, chest, shorts, accent, skirt, style = spec
    m = MeshAcc()
    is_skirt = skirt is not None
    is_big = style == "defender"
    sh = 0.275 if is_big else (0.232 if is_skirt else 0.258)
    wa = 0.215 if is_big else (0.172 if is_skirt else 0.200)
    belt = accent if style in ("shorts_sash", "defender", "shorts_scarf") else WHITE

    # 1. Continuous Torso + Hips + Neck (smoothly blended across Hips=1, Spine=2, Chest=3, Neck=4)
    torso = [
        (0.750, 0.001, 0.001, 0.0,   0.0, shorts, 1, 1, 255),
        (0.775, 0.205, 0.155, 0.0,   0.0, shorts, 1, 1, 255),
        (0.890, 0.228, 0.178, 0.0,   0.0, shorts, 1, 2, 195),
        (0.942, wa+0.022, 0.162, 0.0, 0.0, belt,  1, 2, 128),
        (0.972, wa+0.016, 0.154, 0.0, 0.0, jersey, 2, 1, 185),
        (1.045, wa,    0.145, 0.004, 0.0, jersey, 2, 3, 180),
        (1.185, sh*0.92, 0.184, 0.018, 0.0, jersey, 3, 2, 200),
        (1.265, sh,    0.172, 0.010, 0.0, chest,  3, 3, 255),
        (1.322, sh*0.90, 0.146, 0.0, 0.0, chest,  3, 4, 210),
        (1.365, 0.122, 0.116, 0.0,   0.0, WHITE,  4, 3, 175),
        (1.380, 0.092, 0.090, 0.0,   0.0, skin,   4, 4, 255),
        (1.485, 0.088, 0.086, 0.0,   0.0, skin,   4, 4, 255),
    ]
    m.add_loft(torso, segs=12, axis="y")

    # Chest emblem / sash / scarf / capelet details!
    if style == "skirt_bolt":
        # Rin's iconic yellow lightning bolt on chest!
        m.add_box((0.0, 1.15, 0.185), (0.08, 0.15, 0.03), accent, 3, 2, 200)
        m.add_box((-0.02, 1.19, 0.192), (0.09, 0.045, 0.025), accent, 3, 2, 220)
        m.add_box((0.02, 1.11, 0.192), (0.09, 0.045, 0.025), accent, 3, 2, 190)
    elif style in ("skirt_chevron", "shorts_chevron"):
        col = WHITE if style == "skirt_chevron" else shorts
        m.add_box((0.0, 1.14, 0.184), (0.24, 0.04, 0.03), col, 3, 2, 210)
        m.add_box((0.0, 1.08, 0.176), (0.18, 0.028, 0.028), accent, 2, 3, 190)
    elif style == "shorts_sash":
        m.add_box((0.0, 1.15, 0.186), (0.28, 0.065, 0.03), accent, 3, 2, 200)
        m.add_box((0.0, 1.09, 0.176), (0.24, 0.025, 0.028), WHITE, 2, 3, 190)
    elif style == "shorts_scarf":
        # Arashi's windswept glowing cyan collar scarf + rear trailing tail weighted to bone 17!
        scarf = [
            (1.305, 0.195, 0.175, 0.005, 0.0, accent, 3, 4, 180),
            (1.355, 0.215, 0.185, 0.010, 0.0, accent, 4, 3, 180),
            (1.385, 0.145, 0.135, 0.005, 0.0, WHITE,  4, 3, 220),
        ]
        m.add_loft(scarf, segs=12, axis="y")
        # Flowing scarf ribbon in back (weighted to dynamic tail bone 17!)
        m.add_tube((0.04, 1.32, -0.15), (0.14, 1.04, -0.34), 0.065, 0.045, accent, 17, 3, 185, segs=6)
        m.add_tube((0.14, 1.04, -0.34), (0.20, 0.80, -0.44), 0.045, 0.018, WHITE, 17, 17, 255, segs=6)
    elif style == "defender":
        # Gan's nautical suspender straps & chest pocket badge
        for s in (-1.0, 1.0):
            m.add_box((s * 0.12, 1.12, 0.175), (0.045, 0.28, 0.03), accent, 3, 2, 200)
            m.add_box((s * 0.12, 1.12, -0.165), (0.045, 0.28, 0.03), accent, 3, 2, 200)
    elif style == "skirt_cape":
        # Shio's crisp sea-captain shoulder capelet!
        cape = [
            (1.175, 0.315, 0.235, -0.02, 0.0, accent, 3, 17, 170),
            (1.205, 0.305, 0.228, -0.02, 0.0, jersey, 3, 17, 195),
            (1.325, 0.240, 0.185, -0.01, 0.0, jersey, 3, 4,  215),
            (1.365, 0.135, 0.125,  0.00, 0.0, WHITE,  4, 3,  220),
        ]
        m.add_loft(cape, segs=12, axis="y")

    # 2. Flowing Pleated Tennis Skirt (weighted to Hips=1 & dynamic Skirt=17 so it flares naturally!)
    if is_skirt:
        trim = jersey if key == "rin" else (accent if key == "shio" else WHITE)
        segs = 20
        levels = [
            (0.648, 0.370, skirt, 17, 1, 210),
            (0.672, 0.362, trim,  17, 1, 190),
            (0.700, 0.348, skirt, 17, 1, 165),
            (0.935, 0.228, skirt, 1,  17, 220),
        ]
        rings_v = []
        for (y, rad, col, b0, b1, w0) in levels:
            vs = []
            for i in range(segs):
                ang = i * math.tau / segs
                pleat = 1.0 if i % 2 == 0 else 0.915
                sa, ca = math.sin(ang), math.cos(ang)
                vs.append(m.add_vert((rad * pleat * sa, y + 0.015 * sa * sa, rad * 0.86 * pleat * ca), b0, b1, w0))
            rings_v.append((vs, col))
        for r in range(len(rings_v) - 1):
            va, col = rings_v[r]
            vb, _ = rings_v[r + 1]
            for i in range(segs):
                ni = (i + 1) % segs
                m.add_quad(va[i], va[ni], vb[ni], vb[i], col)

    # 3. Continuous Articulated Legs + Sculpted Sneakers (left: bones 5,6,7; right: bones 8,9,10)
    for side_idx, sx in enumerate((-0.115, 0.115)):
        thigh_b, shin_b, foot_b = (5, 6, 7) if side_idx == 0 else (8, 9, 10)
        hem = 0.675 if is_skirt else (0.585 if is_big else 0.615)
        th_r = 0.122 if is_skirt else (0.145 if is_big else 0.136)
        leg_rings = [
            (0.145, 0.078, 0.080, 0.0,   sx, WHITE,  foot_b, shin_b, 180),
            (0.225, 0.078, 0.079, 0.004, sx, WHITE,  shin_b, foot_b, 205),
            (0.275, 0.086, 0.085, 0.012, sx, jersey, shin_b, shin_b, 255),
            (0.305, 0.092, 0.089, 0.018, sx, WHITE,  shin_b, shin_b, 255),
            (0.330, 0.093, 0.090, 0.024, sx, skin,   shin_b, shin_b, 255),
            (0.415, 0.086, 0.089, 0.044, sx, skin,   shin_b, thigh_b, 185),
            (0.468, 0.090, 0.094, 0.056, sx, skin,   thigh_b, shin_b, 130),
            (0.525, 0.096, 0.099, 0.046, sx, skin,   thigh_b, shin_b, 200),
            (hem,   0.112, 0.112, 0.025, sx, shorts, thigh_b, thigh_b, 255),
            (hem+0.025, th_r, th_r, 0.020, sx, accent, thigh_b, thigh_b, 255),
            (0.760, th_r*1.04, th_r*1.02, 0.006, sx, shorts, thigh_b, 1, 200),
            (0.865, 0.132, 0.132, 0.0,   sx, shorts, 1, thigh_b, 160),
        ]
        m.add_loft(leg_rings, segs=8, axis="y")
        # Sculpted athletic sneaker (attached to foot bone!)
        shoe_rings = [
            (0.000, 0.001, 0.001, 0.062, sx, shorts, foot_b, foot_b, 255),
            (0.004, 0.120, 0.198, 0.062, sx, shorts, foot_b, foot_b, 255),
            (0.032, 0.132, 0.210, 0.064, sx, WHITE,  foot_b, foot_b, 255),
            (0.075, 0.134, 0.208, 0.064, sx, jersey, foot_b, foot_b, 255),
            (0.125, 0.124, 0.180, 0.052, sx, jersey, foot_b, foot_b, 255),
            (0.168, 0.105, 0.125, 0.012, sx, shorts, foot_b, shin_b, 220),
            (0.182, 0.076, 0.078, 0.000, sx, WHITE,  foot_b, shin_b, 190),
        ]
        m.add_loft(shoe_rings, segs=10, axis="y")
        # Crisp white shoelace tongue accent
        m.add_box((sx, 0.135, 0.175), (0.075, 0.032, 0.095), WHITE, foot_b, foot_b, 255)
        m.add_box((sx, 0.105, -0.128), (0.058, 0.085, 0.032), accent, foot_b, foot_b, 255)

    # 4. Continuous Articulated Arms + Wristbands + Stylized Sports Hands (left: 11,12,13; right: 14,15,16)
    arm_reach = 1.12 if is_big else 1.0
    sleeve_col = skin if is_skirt else jersey
    cuff_col = skin if is_skirt else accent
    arm_r = 0.096 if is_big else (0.080 if is_skirt else 0.092)
    for side_idx, sign in enumerate((-1.0, 1.0)):
        u_b, f_b, h_b = (11, 12, 13) if side_idx == 0 else (14, 15, 16)
        x0 = sign * 0.220
        x_elbow = sign * (0.220 + 0.285 * arm_reach)
        x_wrist = sign * (0.220 + 0.565 * arm_reach)
        xs = lambda t: x0 + (x_wrist - x0) * t
        # Note: build along X axis from shoulder -> elbow -> wrist -> hand!
        arm_rings = [
            (xs(0.00), arm_r*0.95, arm_r*0.95, 0.0, 1.26, sleeve_col, 3,   u_b, 155),
            (xs(0.12), arm_r*1.04, arm_r*1.02, 0.0, 1.26, sleeve_col, u_b, 3,   215),
            (xs(0.24), arm_r*0.96, arm_r*0.94, 0.0, 1.26, cuff_col,   u_b, u_b, 255),
            (xs(0.28), 0.072,      0.072,      0.0, 1.26, skin,       u_b, u_b, 255),
            (xs(0.45), 0.068,      0.068,      0.0, 1.26, skin,       u_b, f_b, 185),
            (xs(0.51), 0.066,      0.066,      0.0, 1.26, skin,       f_b, u_b, 140),
            (xs(0.58), 0.070,      0.070,      0.0, 1.26, skin,       f_b, u_b, 215),
            (xs(0.75), 0.064,      0.064,      0.0, 1.26, WHITE,      f_b, f_b, 255),
            (xs(0.78), 0.074,      0.074,      0.0, 1.26, jersey,     f_b, h_b, 210),
            (xs(0.86), 0.072,      0.072,      0.0, 1.26, shorts,     f_b, h_b, 180),
            (xs(0.90), 0.056,      0.056,      0.0, 1.26, skin,       h_b, f_b, 210),
            (xs(1.00), 0.062,      0.054,      0.0, 1.26, skin,       h_b, h_b, 255),
        ]
        # Reverse order on left side so winding stays outward!
        if sign < 0:
            arm_rings.reverse()
        m.add_loft(arm_rings, segs=8, axis="x")
        # Clean stylized sports mitten/grip fist (far cleaner than 5 loose spheres!)
        m.add_sphere((x_wrist + sign * 0.035, 1.26, 0.008), (0.076, 0.072, 0.064), skin, h_b, h_b, 255, segs=8, rings=4)
        m.add_sphere((x_wrist + sign * 0.012, 1.30, 0.052), (0.044, 0.036, 0.038), skin, h_b, h_b, 255, segs=6, rings=3)

    m.export_ssm(OUT_DIR / f"body_{key}.ssm", REST_BONES)


def build_mascot_body(spec):
    """Build adorable chibi Sun-Penguin mascot body for Sol (阳阳) using the same 18-bone rig!"""
    key, skin, jersey, chest, shorts, accent, _, _ = spec
    m = MeshAcc()
    # Plump cute penguin torso + cream belly + sporty sun-band & scarf!
    body = [
        (0.56, 0.001, 0.001, 0.0, 0.0, jersey, 1, 1, 255),
        (0.62, 0.255, 0.225, 0.0, 0.0, jersey, 1, 1, 255),
        (0.78, 0.325, 0.285, 0.01, 0.0, jersey, 1, 2, 200),
        (0.95, 0.335, 0.295, 0.015, 0.0, jersey, 2, 1, 190),
        (1.12, 0.305, 0.265, 0.01, 0.0, jersey, 3, 2, 200),
        (1.26, 0.255, 0.225, 0.0, 0.0, accent, 3, 4, 210),
        (1.33, 0.215, 0.195, 0.0, 0.0, WHITE,  4, 3, 220),
        (1.42, 0.145, 0.135, 0.0, 0.0, jersey, 4, 4, 255),
    ]
    m.add_loft(body, segs=14, axis="y")
    # Cream soft belly patch on front
    m.add_sphere((0.0, 0.94, 0.145), (0.245, 0.275, 0.175), chest, 2, 1, 200, segs=12, rings=6)
    # Golden sun emblem on chest
    m.add_sphere((0.0, 1.15, 0.275), (0.068, 0.068, 0.030), accent, 3, 2, 220, segs=8, rings=4)
    # Cute bouncing penguin tail in back (bone 17)
    m.add_tube((0.0, 0.72, -0.24), (0.0, 0.68, -0.40), 0.095, 0.025, jersey, 17, 1, 210, segs=6)

    # Cute sturdy penguin feet + sporty sneakers (bones 5..10)
    for side_idx, sx in enumerate((-0.135, 0.135)):
        tb, sb, fb = (5, 6, 7) if side_idx == 0 else (8, 9, 10)
        leg = [
            (0.15, 0.088, 0.088, 0.0, sx, accent, fb, sb, 200),
            (0.36, 0.095, 0.095, 0.0, sx, jersey, sb, tb, 180),
            (0.62, 0.118, 0.115, 0.0, sx, jersey, tb, 1,  190),
        ]
        m.add_loft(leg, segs=8, axis="y")
        # Wide orange-gold sporty webbed sneakers!
        shoe = [
            (0.00, 0.001, 0.001, 0.075, sx, shorts, fb, fb, 255),
            (0.01, 0.145, 0.215, 0.075, sx, WHITE,  fb, fb, 255),
            (0.06, 0.152, 0.220, 0.075, sx, 0xFF9124, fb, fb, 255),
            (0.13, 0.132, 0.165, 0.035, sx, accent, fb, fb, 255),
            (0.17, 0.088, 0.090, 0.000, sx, WHITE,  fb, sb, 220),
        ]
        m.add_loft(shoe, segs=10, axis="y")

    # Expressive articulated flipper-arms + gold wristbands (bones 11..16)
    for side_idx, sign in enumerate((-1.0, 1.0)):
        ub, fb, hb = (11, 12, 13) if side_idx == 0 else (14, 15, 16)
        x0 = sign * 0.26
        x1 = sign * 0.78
        xs = lambda t: x0 + (x1 - x0) * t
        flipper = [
            (xs(0.00), 0.110, 0.080, 0.0, 1.18, jersey, 3,  ub, 160),
            (xs(0.30), 0.118, 0.068, 0.0, 1.18, jersey, ub, ub, 255),
            (xs(0.55), 0.105, 0.058, 0.0, 1.18, jersey, fb, ub, 180),
            (xs(0.78), 0.088, 0.054, 0.0, 1.18, accent, fb, hb, 210),
            (xs(0.95), 0.076, 0.048, 0.0, 1.18, WHITE,  hb, hb, 255),
            (xs(1.04), 0.001, 0.001, 0.0, 1.18, WHITE,  hb, hb, 255),
        ]
        if sign < 0:
            flipper.reverse()
        m.add_loft(flipper, segs=8, axis="x")

    m.export_ssm(OUT_DIR / f"body_{key}.ssm", REST_BONES)


def build_racquet(idx, spec):
    """Build 8 distinct signature racquet geometries (single static mesh each, ~240 tris!)."""
    _, _, jersey, _, shorts, accent, _, _ = spec
    m = MeshAcc()
    # Grip handle along +X
    grip = [
        (-0.165, 0.001, 0.001, 0.0, 0.0, shorts, 0, 0, 255),
        (-0.160, 0.052, 0.052, 0.0, 0.0, accent, 0, 0, 255),
        (-0.125, 0.044, 0.044, 0.0, 0.0, shorts, 0, 0, 255),
        (0.135,  0.039, 0.039, 0.0, 0.0, WHITE,  0, 0, 255),
        (0.175,  0.042, 0.042, 0.0, 0.0, jersey, 0, 0, 255),
        (0.225,  0.035, 0.035, 0.0, 0.0, shorts, 0, 0, 255),
    ]
    m.add_loft(grip, segs=6, axis="x")

    # Throat V-bars
    for s in (-1.0, 1.0):
        p0 = (0.19, s * 0.012, 0.0)
        p1 = (0.49, s * 0.195, 0.0)
        m.add_tube(p0, p1, 0.024, 0.028, jersey if idx % 2 == 0 else shorts, 0, segs=6)

    # Distinct signature hoop shape per character!
    hoop_cx = 0.745
    rx, ry = [
        (0.325, 0.258),  # 0 Rin: AeroBolt sleek oval
        (0.305, 0.248),  # 1 Mio: TwinWing nimble frame
        (0.355, 0.285),  # 2 Kai: HexHammer oversized power frame
        (0.320, 0.262),  # 3 Sora: ClassicTear
        (0.330, 0.268),  # 4 Arashi: VortexSpiral
        (0.365, 0.305),  # 5 Gan: FortressWide giant defensive hoop!
        (0.340, 0.252),  # 6 Shio: RiptideBlade elongated volley head
        (0.335, 0.278),  # 7 Sol: SolarCorona radiant ring
    ][idx]

    steps = 20
    sec = 5
    rim_rings = []
    for i in range(steps):
        ang = i * math.tau / steps
        sa, ca = math.sin(ang), math.cos(ang)
        # Signature frame silhouette tweaks!
        mod_x = rx
        mod_y = ry
        if idx == 2:  # Kai hexagonal power bevel
            mod_x *= 1.0 + 0.05 * math.cos(6 * ang)
            mod_y *= 1.0 + 0.05 * math.cos(6 * ang)
        elif idx == 3:  # Sora teardrop taper toward throat
            mod_y *= 0.88 + 0.18 * (0.5 + 0.5 * ca)
        elif idx == 7:  # Sol subtle sun-crown flare
            mod_x *= 1.0 + 0.04 * math.cos(8 * ang)
        vs = []
        for j in range(sec):
            a2 = j * math.tau / sec
            d2, o2 = math.sin(a2), math.cos(a2)
            px = hoop_cx + (mod_x + 0.030 * o2) * ca
            py = (mod_y + 0.030 * o2) * sa
            pz = 0.033 * d2
            vs.append(m.add_vert((px, py, pz), 0, 0, 255))
        col = accent if i in (0, 1, 9, 10, 19) else (WHITE if i % 5 == 2 else jersey)
        rim_rings.append((vs, col))

    for i in range(steps):
        va, col = rim_rings[i]
        vb, _ = rim_rings[(i + 1) % steps]
        for j in range(sec):
            nj = (j + 1) % sec
            m.add_quad(va[j], vb[j], vb[nj], va[nj], col)

    # Signature wing/emblem ornaments on rim!
    if idx == 1:  # Mio twin-wing fins
        for s in (-1.0, 1.0):
            m.add_box((hoop_cx + 0.02, s * (ry + 0.04), 0.0), (0.14, 0.04, 0.025), accent, 0)
    elif idx == 7:  # Sol golden sun-ray spikes on top!
        for k in (-1, 0, 1):
            a = k * 0.35
            m.add_box((hoop_cx + (rx + 0.045) * math.cos(a), (ry + 0.045) * math.sin(a), 0.0), (0.055, 0.038, 0.025), accent, 0)

    # Crisp string bed (4 cross + 5 main thin double-sided strips — super low tris!)
    for across in (False, True):
        count, along, span = (3, rx * 0.94, ry * 0.88) if across else (4, ry * 0.92, rx * 0.88)
        for k in range(-count, count + 1):
            u = k / (count + 0.6)
            half_len = along * math.sqrt(max(0.05, 1.0 - u * u))
            off = u * span
            col = 0xFFFBED if across else 0xC7EAFA
            if across:
                p = [
                    m.add_vert((hoop_cx - half_len, off - 0.005, 0.001)),
                    m.add_vert((hoop_cx + half_len, off - 0.005, 0.001)),
                    m.add_vert((hoop_cx + half_len, off + 0.005, 0.001)),
                    m.add_vert((hoop_cx - half_len, off + 0.005, 0.001)),
                ]
            else:
                p = [
                    m.add_vert((hoop_cx + off - 0.005, -half_len, 0.0)),
                    m.add_vert((hoop_cx + off + 0.005, -half_len, 0.0)),
                    m.add_vert((hoop_cx + off + 0.005,  half_len, 0.0)),
                    m.add_vert((hoop_cx + off - 0.005,  half_len, 0.0)),
                ]
            m.add_quad(p[0], p[1], p[2], p[3], col)

    m.export_ssm(OUT_DIR / f"racquet_{idx}.ssm", [(0.0, 0.0, 0.0)])


def main():
    clear_scene()
    for idx, spec in enumerate(CHARACTERS):
        if spec[7] == "mascot":
            build_mascot_body(spec)
        else:
            build_humanoid_body(spec)
        build_racquet(idx, spec)
    print("All 8 skinned bodies & 8 signature racquets built successfully in Blender 4.5!")


if __name__ == "__main__":
    main()

#ifdef GL_ES
precision highp float;
#endif

#if __VERSION__ >= 130
in highp vec3 vertexPosition;
in vec2 vertexTexCoord;
in vec3 vertexNormal;
in vec4 vertexColor;
in vec4 vertexBones; // x=b0, y=b1, z=w0 (0..255), w=w1 (0..255)
out mediump vec2 fragTexCoord;
out mediump vec4 fragColor;
#else
attribute highp vec3 vertexPosition;
attribute vec2 vertexTexCoord;
attribute vec3 vertexNormal;
attribute vec4 vertexColor;
attribute vec4 vertexBones;
varying mediump vec2 fragTexCoord;
varying mediump vec4 fragColor;
#endif

uniform highp mat4 uViewProj;
uniform highp mat4 uModel;
// 18 affine 3x4 bone matrices stored as 54 vec4 rows -> 100% identical across GL 3.3, GLES 3.0, WebGL!
uniform highp vec4 uBones[54];
uniform vec4 uSunDir;
uniform vec4 uSunColor; // xyz = sun tint, w = rim strength
uniform vec4 uSkyColor; // xyz = sky fill, w = glow pulse
uniform vec4 uRimColor; // xyz = rim/charge aura tint, w = extra emissive
uniform vec3 uCamPos;

highp vec3 bonePos(int idx, highp vec4 p) {
    int base = idx * 3;
    return vec3(
        dot(uBones[base], p),
        dot(uBones[base + 1], p),
        dot(uBones[base + 2], p)
    );
}

vec3 boneNorm(int idx, vec3 n) {
    int base = idx * 3;
    return vec3(
        dot(uBones[base].xyz, n),
        dot(uBones[base + 1].xyz, n),
        dot(uBones[base + 2].xyz, n)
    );
}

void main() {
    int b0 = int(clamp(vertexBones.x + 0.5, 0.0, 17.0));
    int b1 = int(clamp(vertexBones.y + 0.5, 0.0, 17.0));
    float w0 = vertexBones.z / 255.0;
    float w1 = vertexBones.w / 255.0;

    highp vec4 p4 = vec4(vertexPosition, 1.0);
    highp vec3 p0 = bonePos(b0, p4);
    highp vec3 p1 = (w1 > 0.002) ? bonePos(b1, p4) : p0;
    highp vec3 localPos = p0 * w0 + p1 * w1;

    vec3 n0 = boneNorm(b0, vertexNormal);
    vec3 n1 = (w1 > 0.002) ? boneNorm(b1, vertexNormal) : n0;
    vec3 localNorm = normalize(n0 * w0 + n1 * w1);

    highp vec4 worldPos = uModel * vec4(localPos, 1.0);
    vec3 n = normalize(mat3(uModel) * localNorm);

    // World-space 2-band Mario-Tennis cel lighting + Fresnel rim + charge aura glow!
    float ndotl = dot(n, uSunDir.xyz);
    float cel = smoothstep(0.05, 0.25, ndotl);
    float hemi = 0.5 + 0.5 * n.y;
    vec3 amb = mix(uSkyColor.rgb * 0.80, uSkyColor.rgb * 1.04, hemi);
    vec3 lit = amb * (0.76 + 0.30 * cel) * mix(vec3(1.0), uSunColor.rgb, cel * 0.65);

    vec3 viewDir = normalize(uCamPos - worldPos.xyz);
    float fresnel = pow(1.0 - max(dot(n, viewDir), 0.0), 2.3);
    float rim = fresnel * (uSunColor.w + uRimColor.w * 0.85);
    float spec = smoothstep(0.82, 0.93, ndotl) * 0.15;

    vec4 col = vertexColor;
    col.rgb = clamp(col.rgb * lit + uRimColor.rgb * rim + vec3(spec) + uRimColor.rgb * (uRimColor.w * 0.14), 0.0, 1.0);

    fragTexCoord = vertexTexCoord;
    fragColor = col;
    gl_Position = uViewProj * worldPos;
}

#ifdef GL_ES
precision highp float;
#endif

#if __VERSION__ >= 130
in highp vec3 vertexPosition;
in vec2 vertexTexCoord;
in vec3 vertexNormal;
in vec4 vertexColor;
out mediump vec2 fragTexCoord;
out mediump vec4 fragColor;
#else
attribute highp vec3 vertexPosition;
attribute vec2 vertexTexCoord;
attribute vec3 vertexNormal;
attribute vec4 vertexColor;
varying mediump vec2 fragTexCoord;
varying mediump vec4 fragColor;
#endif

uniform highp mat4 mvp;
uniform highp mat4 uModel;
uniform vec4 uSunDir;   // xyz = normalized sun dir, w = 1.0 enables world cel lighting
uniform vec4 uSunColor; // xyz = sun tint, w = rim strength
uniform vec4 uSkyColor; // xyz = sky fill, w = wind time
uniform vec4 uRimColor; // xyz = rim tint, w = wind amp
uniform vec4 uNetHit;   // xy = net hit pos, z = age, w = ripple strength
uniform vec3 uCamPos;

void main() {
    highp vec3 pos = vertexPosition;

    // Zero-draw vertex-shader wind wave for palms, banners, and grass
    if (uRimColor.w > 0.0001 && pos.y > 0.85) {
        float h = clamp((pos.y - 0.85) * 0.28, 0.0, 1.5);
        float phase = uSkyColor.w * 2.4 + pos.x * 0.35 + pos.z * 0.25;
        pos.x += sin(phase) * uRimColor.w * h;
        pos.z += cos(phase * 0.83) * uRimColor.w * 0.55 * h;
    }

    // Dynamic net cord ripple when ball clips the net tape
    if (uNetHit.w > 0.0001) {
        float dist = length(pos.xy - uNetHit.xy);
        float wave = sin(dist * 6.5 - uNetHit.z * 28.0) * exp(-dist * 0.65) * uNetHit.w;
        float tape = clamp(pos.y * 1.1, 0.0, 1.0);
        pos.z += wave * 0.14 * tape;
    }

    vec4 col = vertexColor;
    if (uSunDir.w > 0.5) {
        vec3 n = normalize(mat3(uModel) * vertexNormal);
        vec3 wpos = (uModel * vec4(pos, 1.0)).xyz;
        float ndotl = dot(n, uSunDir.xyz);
        // Crisp 2-band Mario-Tennis cel lighting + warm-cool hemisphere fill
        float cel = smoothstep(0.06, 0.26, ndotl);
        float hemi = 0.5 + 0.5 * n.y;
        vec3 amb = mix(uSkyColor.rgb * 0.78, uSkyColor.rgb, hemi);
        vec3 lit = amb * (0.76 + 0.28 * cel) * mix(vec3(1.0), uSunColor.rgb, cel * 0.65);
        // Specular sun glint + Fresnel rim light
        vec3 viewDir = normalize(uCamPos - wpos);
        float fresnel = pow(1.0 - max(dot(n, viewDir), 0.0), 2.5);
        float rim = fresnel * uSunColor.w;
        float spec = smoothstep(0.84, 0.94, ndotl) * 0.14;
        col.rgb = clamp(col.rgb * lit + uRimColor.rgb * rim + vec3(spec), 0.0, 1.0);
    }

    fragTexCoord = vertexTexCoord;
    fragColor = col;
    gl_Position = mvp * vec4(pos, 1.0);
}

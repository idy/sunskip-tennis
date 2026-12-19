#ifdef GL_ES
precision mediump float;
#endif

#if __VERSION__ >= 130
in mediump vec2 fragTexCoord;
in mediump vec4 fragColor;
out vec4 finalColor;
#define SAMPLE texture
#else
varying mediump vec2 fragTexCoord;
varying mediump vec4 fragColor;
#define finalColor gl_FragColor
#define SAMPLE texture2D
#endif

uniform sampler2D texture0;
uniform vec4 colDiffuse;
uniform vec4 landmarks;
uniform vec4 pose;      // x=lid(0..1), y=mouth(-1..1), z=style(0=blink,1=happy,2=wink,3=fierce), w=skin_tan
uniform vec4 faceExtra; // x=gaze_x(-1..1), y=gaze_y(-1..1), z=brow_furrow(0..1), w=is_mascot(0/1)

vec3 expression(vec2 atlas, vec3 original) {
    vec2 point = atlas - landmarks.xy;
    float size = landmarks.z / 50.0;
    float sideSign = point.x >= 0.0 ? 1.0 : -1.0;
    vec2 eye = vec2(abs(point.x) - landmarks.z, point.y) / size;
    vec3 skin = mix(vec3(1.0, 0.90, 0.84), vec3(0.955, 0.635, 0.45), pose.w);
    if (faceExtra.w > 0.5) {
        skin = vec3(1.0, 0.96, 0.86); // Sol Sun-Penguin cream face!
    }

    // Fierce/focus furrowed eyebrows above eyes during charge/smash!
    if (faceExtra.z > 0.05 && abs(eye.x) < 36.0 && eye.y < -22.0 && eye.y > -48.0) {
        float browY = -34.0 + (eye.x * -0.26) * faceExtra.z;
        float brow = 1.0 - smoothstep(1.8, 4.2, abs(eye.y - browY));
        float span = 1.0 - smoothstep(22.0, 32.0, abs(eye.x));
        original = mix(original, vec3(0.24, 0.10, 0.12), brow * span * faceExtra.z * 0.85);
    }

    // Wink mode (pose.z > 1.5 && pose.z < 2.5) closes only one eye!
    float eyeClose = pose.x;
    if (pose.z > 1.5 && pose.z < 2.5 && sideSign < 0.0) {
        eyeClose = 0.0;
    }
    float happyArch = (pose.z > 0.5 && pose.z < 2.5) ? 1.0 : 0.0;

    if (eyeClose > 0.01 && abs(eye.x) < 42.0 && abs(eye.y) < 39.0) {
        float sweep = eye.x / 31.0;
        float curve = 6.0 - happyArch * 10.0 + happyArch * 13.0 * sweep * sweep - 3.2 * sweep;
        float lid = 1.0 - smoothstep(1.3, 3.6, abs(eye.y - curve) + 1.6 * sweep * sweep);
        float wing = 1.0 - smoothstep(0.86, 1.18, abs(sweep));
        float fill = 1.0 - smoothstep(0.86, 1.06, length((eye + vec2(0.0, 4.0)) / vec2(39.0, 35.0)));
        vec3 cheek = mix(skin, vec3(1.0, 0.47, 0.4), smoothstep(8.0, 40.0, eye.y) * 0.42);
        vec3 closed = mix(mix(original, cheek, fill), vec3(0.215, 0.078, 0.118), lid * wing);
        return mix(original, closed, eyeClose);
    }

    vec2 lip = vec2(point.x, atlas.y - landmarks.w) / size;
    // Mascot Sol already has a painted beak; modulate open-mouth cheer lightly instead of erasing beak
    if (faceExtra.w < 0.5 && abs(lip.x) < 25.0 && abs(lip.y) < 22.0 && abs(pose.y) > 0.01) {
        float mask = 1.0 - smoothstep(0.74, 1.0, length(lip / vec2(25.0, 20.0)));
        vec3 clear = mix(original, skin, mask);
        if (pose.y < -0.6) {
            float unhappy = 1.0 - smoothstep(0.5, 1.55, abs(lip.y - 0.025 * lip.x * lip.x + 2.0) + 0.005 * lip.x * lip.x);
            return mix(clear, vec3(0.54, 0.17, 0.11), unhappy);
        }
        if (pose.y < 0.0) {
            // Surprised 'O' gasp mouth (on lob / miss / block shock!)
            float r = length(lip / vec2(9.5, 11.0));
            float inside = 1.0 - smoothstep(0.82, 1.05, r);
            float rim = smoothstep(0.75, 0.92, r) * (1.0 - smoothstep(0.95, 1.12, r));
            vec3 ocol = mix(vec3(0.68, 0.16, 0.22), vec3(0.32, 0.08, 0.12), rim);
            return mix(clear, ocol, clamp(inside + rim, 0.0, 1.0));
        }
        float across = lip.x / (15.0 + 5.0 * pose.y);
        float curve = across * across;
        float top = -6.5 * pose.y - 3.0 * curve;
        float bottom = 15.5 * pose.y - 26.0 * curve * pose.y;
        float border = max(max(top - lip.y, lip.y - bottom), abs(lip.x) - 19.0);
        vec3 inside = mix(vec3(0.56, 0.092, 0.14), vec3(1.0, 0.49, 0.47), smoothstep(1.0, 2.8, lip.y - 5.0 * curve));
        inside = mix(vec3(1.0, 0.95, 0.86), inside, smoothstep(1.3, 2.6, lip.y - top));
        vec3 painted = mix(inside, vec3(0.36, 0.086, 0.15), smoothstep(-1.45, -0.1, border));
        return mix(painted, clear, smoothstep(0.0, 1.25, border));
    }
    return original;
}

void main() {
    vec2 uv = fragTexCoord;
    // Live eye-gaze shift inside eye iris region when tracking the ball!
    vec2 atlas = uv * vec2(780.0, 390.0);
    if (length(faceExtra.xy) > 0.02 && pose.x < 0.2) {
        vec2 point = atlas - landmarks.xy;
        float size = landmarks.z / 50.0;
        vec2 eye = vec2(abs(point.x) - landmarks.z, point.y) / size;
        float irisMask = 1.0 - smoothstep(14.0, 22.0, length(eye));
        uv -= (faceExtra.xy * vec2(5.5, 3.5) / vec2(780.0, 390.0)) * irisMask;
    }
    vec4 base = SAMPLE(texture0, uv);
    finalColor = vec4(expression(atlas, base.rgb), base.a) * colDiffuse * fragColor;
}

#ifdef GL_ES
precision highp float;
#endif

#if __VERSION__ >= 130
in highp vec3 vertexPosition;
in vec2 vertexTexCoord;
in vec4 vertexColor;
out mediump vec2 fragTexCoord;
out mediump vec4 fragColor;
#else
attribute highp vec3 vertexPosition;
attribute vec2 vertexTexCoord;
attribute vec4 vertexColor;
varying mediump vec2 fragTexCoord;
varying mediump vec4 fragColor;
#endif

uniform highp mat4 mvp;

void main() {
    fragTexCoord = vertexTexCoord;
    fragColor = vertexColor;
    gl_Position = mvp * vec4(vertexPosition, 1.0);
}

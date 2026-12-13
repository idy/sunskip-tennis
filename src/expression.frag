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
uniform vec4 pose;

vec3 expression(vec2 atlas,vec3 original) {
    vec2 point=atlas-landmarks.xy;
    float size=landmarks.z/50.0;
    vec2 eye=vec2(abs(point.x)-landmarks.z,point.y)/size;
    vec3 skin=mix(vec3(1.0,0.90,0.84),vec3(0.975,0.645,0.47),pose.w);
    if(pose.x>0.0 && abs(eye.x)<42.0 && abs(eye.y)<39.0) {
        float sweep=eye.x/31.0;
        float curve=6.0-pose.z*10.0+pose.z*13.0*sweep*sweep-3.2*sweep;
        float lid=1.0-smoothstep(1.3,3.6,abs(eye.y-curve)+1.6*sweep*sweep);
        float wing=1.0-smoothstep(0.86,1.18,abs(sweep));
        float fill=1.0-smoothstep(0.86,1.06,length((eye+vec2(0.,4.))/vec2(39.,35.)));
        vec3 cheek=mix(skin,vec3(1.,0.47,0.4),smoothstep(8.,40.,eye.y)*0.42);
        vec3 closed=mix(mix(original,cheek,fill),vec3(0.215,0.078,0.118),lid*wing);
        return mix(original,closed,pose.x);
    }
    vec2 lip=vec2(point.x,atlas.y-landmarks.w)/size;
    if(abs(lip.x)<25.0 && abs(lip.y)<22.0 && abs(pose.y)>0.01){
        float mask=1.0-smoothstep(0.74,1.0,length(lip/vec2(25.,20.)));
        vec3 clear=mix(original,skin,mask);
        if(pose.y<0.0) {
            float unhappy=1.0-smoothstep(0.5,1.55,abs(lip.y-0.025*lip.x*lip.x+2.0)+0.005*lip.x*lip.x);
            return mix(clear,vec3(0.54,0.17,0.11),unhappy);
        }
        float across=lip.x/(15.+5.*pose.y);
        float curve=across*across;
        float top=-6.5*pose.y-3.0*curve;
        float bottom=15.5*pose.y-26.0*curve*pose.y;
        float border=max(max(top-lip.y,lip.y-bottom),abs(lip.x)-19.);
        vec3 inside=mix(vec3(0.56,0.092,0.14),vec3(1.,0.49,0.47),smoothstep(1.,2.8,lip.y-5.*curve));
        inside=mix(vec3(1.,0.95,0.86),inside,smoothstep(1.3,2.6,lip.y-top));
        vec3 painted=mix(inside,vec3(0.36,0.086,0.15),smoothstep(-1.45,-0.1,border));
        return mix(painted,clear,smoothstep(0.,1.25,border));
    }
    return original;
}

void main() {
    vec4 base=SAMPLE(texture0,fragTexCoord);
    finalColor=vec4(expression(fragTexCoord*vec2(780.,390.),base.rgb),base.a)*colDiffuse*fragColor;
}

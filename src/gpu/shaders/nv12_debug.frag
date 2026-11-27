#version 300 es

precision highp float;

in vec2 v_uv;

uniform sampler2D u_y;
uniform sampler2D u_uv;

out vec4 frag_color;

void main() {
    vec2 uv = vec2(
        fract(v_uv.x * 3.0),
        1.0 - v_uv.y
    );

    float value;

    if (v_uv.x < 1.0 / 3.0) {
        value = texture(u_y, uv).r;
    } else if (v_uv.x < 2.0 / 3.0) {
        value = texture(u_uv, uv).r;
    } else {
        value = texture(u_uv, uv).g;
    }

    frag_color = vec4(
        vec3(value),
        1.0
    );
}

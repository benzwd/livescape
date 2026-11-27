#version 300 es

precision highp float;

in vec2 v_uv;

uniform float u_time;

out vec4 frag_color;

void main() {
    float r = v_uv.x;
    float g = 1.0 - v_uv.y;
    float b = (sin(u_time) + 1.0) * 0.5;

    frag_color = vec4(r, g, b, 1.0);
}

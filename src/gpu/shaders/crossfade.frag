#version 300 es

precision highp float;

in vec2 v_uv;

out vec4 frag_color;

uniform sampler2D u_old_texture;
uniform sampler2D u_new_texture;

uniform float u_progress;

void main() {
    vec4 old_color = texture(
        u_old_texture,
        v_uv
    );

    vec4 new_color = texture(
        u_new_texture,
        v_uv
    );

    float progress = clamp(
        u_progress,
        0.0,
        1.0
    );

    frag_color = mix(
        old_color,
        new_color,
        progress
    );
}

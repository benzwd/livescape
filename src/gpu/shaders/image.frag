#version 300 es

precision highp float;

in vec2 v_uv;

uniform sampler2D u_image;

uniform vec2 u_source_size;
uniform vec2 u_target_size;

uniform int u_scale_mode;

out vec4 frag_color;

vec2 calculate_uv() {
    vec2 uv = vec2(
        v_uv.x,
        1.0 - v_uv.y
    );

    vec2 ratio =
        u_target_size / u_source_size;

    vec2 displayed_size;

    if (u_scale_mode == 0) {
        // Fill
        float scale = max(ratio.x, ratio.y);
        displayed_size = u_source_size * scale;

    } else if (u_scale_mode == 1) {
        // Fit
        float scale = min(ratio.x, ratio.y);
        displayed_size = u_source_size * scale;

    } else if (u_scale_mode == 2) {
        // Stretch
        displayed_size = u_target_size;

    } else {
        // Center
        displayed_size = u_source_size;
    }

    return (uv - 0.5)
        * u_target_size
        / displayed_size
        + 0.5;
}

void main() {
    vec2 uv = calculate_uv();

    if (
        any(lessThan(uv, vec2(0.0))) ||
        any(greaterThan(uv, vec2(1.0)))
    ) {
        frag_color = vec4(0.0, 0.0, 0.0, 1.0);
        return;
    }

    vec3 rgb = texture(u_image, uv).rgb;

    frag_color = vec4(rgb, 1.0);
}

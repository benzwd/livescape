#version 300 es

precision highp float;

in vec2 v_uv;

uniform sampler2D u_y;
uniform sampler2D u_uv;

uniform vec2 u_source_size;
uniform vec2 u_target_size;

uniform int u_scale_mode;
uniform int u_full_range;
uniform int u_bt601;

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

vec3 yuv_to_rgb(
    float y,
    float u,
    float v
) {
    if (u_full_range == 1) {
        u -= 128.0 / 255.0;
        v -= 128.0 / 255.0;
    } else {
        y = (y * 255.0 - 16.0) / 219.0;
        u = (u * 255.0 - 128.0) / 224.0;
        v = (v * 255.0 - 128.0) / 224.0;
    }

    vec3 rgb;

    if (u_bt601 == 1) {
        rgb = vec3(
            y + 1.402 * v,
            y - 0.344136 * u - 0.714136 * v,
            y + 1.772 * u
        );
    } else {
        rgb = vec3(
            y + 1.5748 * v,
            y - 0.187324 * u - 0.468124 * v,
            y + 1.8556 * u
        );
    }

    return clamp(rgb, 0.0, 1.0);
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

    float y = texture(u_y, uv).r;

    vec2 chroma = texture(u_uv, uv).rg;

    vec3 rgb = yuv_to_rgb(
        y,
        chroma.r,
        chroma.g
    );

    frag_color = vec4(rgb, 1.0);
}

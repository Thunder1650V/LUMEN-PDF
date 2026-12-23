// SPDX-License-Identifier: GPL-2.0-or-later
#pragma once

// UV is local to one pane. No desktop image is sent back to LUMEN.
constexpr char lensFragment[] = R"GLSL(
uniform sampler2D sampler;
#ifdef LUMEN_PADDED
uniform vec2 sampleRatio;
#endif
uniform vec2 extent;
uniform float radius;
uniform float bend;
uniform float rimWidth;
in vec2 texcoord0;
out vec4 fragColor;

void main()
{
    vec2 center = (texcoord0 - 0.5) * extent;
    vec2 corner = abs(center) - (extent * 0.5 - radius);
    vec2 radial = max(corner, vec2(0.0));
    float distanceIn = radius - length(radial) - min(max(corner.x, corner.y), 0.0);
    if (distanceIn < 0.0 || distanceIn >= rimWidth) discard;
    vec2 normal = sign(center) * radial / max(0.001, length(radial));
    float t = distanceIn / rimWidth;
    float curve = (1.0 - t) * (1.0 - t) * smoothstep(0.0, 0.12, t);
    vec2 offset = normal * curve * bend / extent;
    vec2 uv = texcoord0 - offset;
#ifdef LUMEN_PADDED
    uv *= sampleRatio;
    offset *= sampleRatio;
#endif
    vec4 glass = texture(sampler, uv);
    glass.r = texture(sampler, uv - 0.035 * offset).r;
    glass.b = texture(sampler, uv + 0.035 * offset).b;
    fragColor = glass;
}
)GLSL";

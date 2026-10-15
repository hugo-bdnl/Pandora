#version 460
// Geometrie de test : cube (36 sommets) ou quad (6 sommets) unitaires generes sans tampon de sommets.
// Le cube va de -0.5 a +0.5 ; le quad est dans le plan z = 0, de -0.5 a +0.5.
layout(push_constant) uniform Push {
    mat4 mvp;       // projection * vue (rotation seule) * modele relatif camera
    vec4 color;
    uint mesh;      // 0 : cube, 1 : quad
    uint shade;     // 1 : teinte par face (affichage), 0 : couleur unie (capture mesuree)
} pc;

layout(location = 0) out vec4 v_color;

const uvec2 kCorner[6] = uvec2[6](uvec2(0, 0), uvec2(1, 0), uvec2(0, 1), uvec2(0, 1), uvec2(1, 0), uvec2(1, 1));

void main() {
    uint i = uint(gl_VertexIndex);
    vec2 uv = vec2(kCorner[i % 6u]) - vec2(0.5);
    vec3 p = vec3(0.0);
    float tint = 1.0;
    if (pc.mesh == 0u) {
        uint face = i / 6u;
        uint axis = face / 2u;
        float side = float(face % 2u) * 2.0 - 1.0;
        p[axis] = 0.5 * side;
        p[(axis + 1u) % 3u] = uv.x;
        p[(axis + 2u) % 3u] = uv.y;
        tint = 0.55 + 0.45 * float(face) / 5.0;
    } else {
        p = vec3(uv, 0.0);
    }
    gl_Position = pc.mvp * vec4(p, 1.0);
    v_color = vec4(pc.color.rgb * (pc.shade == 1u ? tint : 1.0), pc.color.a);
}

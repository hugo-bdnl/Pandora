// UBO de frame de l'atmosphere (set 0, binding 0). Miroir de AtmosphereFrameGpu (atmosphere_pass.cpp).
#ifndef ATMOSPHERE_FRAME_GLSL
#define ATMOSPHERE_FRAME_GLSL
layout(std140, set = 0, binding = 0) uniform Frame {
    mat4 view;       // rotation monde -> vue
    vec4 up_r;       // xyz : verticale locale (centre Terre -> camera, ICRF), w : rayon camera (km)
    vec4 sun;        // xyz : direction du Soleil depuis la Terre (ICRF), w : eclairement relatif a 1 UA
    vec4 proj;       // x : P00, y : P11, z : plan proche (m), w : distance max des froxels (km)
    vec4 info;       // x, y : taille de la cible (px), z : mode (0 dans l'atmosphere, 1 espace)
} frame;

// Direction du rayon (monde) du pixel de coordonnees NDC `ndc` ; `dv` recoit la direction en vue.
vec3 pixelRay(vec2 ndc, out vec3 dv) {
    dv = normalize(vec3(ndc.x / frame.proj.x, ndc.y / frame.proj.y, -1.0));
    return dv * mat3(frame.view);  // = transpose(mat3(view)) * dv
}
#endif

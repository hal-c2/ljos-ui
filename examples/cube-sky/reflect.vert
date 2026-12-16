// An unshaded material's fragment shader has no surface of its own, so
// where the sphere is and which way it faces come from here.
VARYING vec3 world;
VARYING vec3 facing;

void MAIN()
{
    world = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
    facing = NORMAL_MATRIX * NORMAL;
    POSITION = MODELVIEWPROJECTION_MATRIX * vec4(VERTEX, 1.0);
}

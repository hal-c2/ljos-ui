// A mirror: the view direction bounced off the surface, looked up in the
// same cube the sky box shows.
VARYING vec3 world;
VARYING vec3 facing;

void MAIN()
{
    vec3 seen = normalize(world - CAMERA_POSITION);
    vec3 bounced = reflect(seen, normalize(facing));
    FRAGCOLOR = vec4(texture(sky, bounced).rgb, 1.0);
}

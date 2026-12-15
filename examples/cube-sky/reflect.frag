// A mirror: the view direction bounced off the surface, looked up in the
// same cube the sky box shows.
void MAIN()
{
    vec3 seen = normalize(VAR_WORLD_POSITION - CAMERA_POSITION);
    vec3 bounced = reflect(seen, normalize(VAR_WORLD_NORMAL));
    FRAGCOLOR = vec4(texture(sky, bounced).rgb, 1.0);
}

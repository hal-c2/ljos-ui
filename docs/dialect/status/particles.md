# Particles

Particle systems: Qt's particle types, which `Ljos.Particles` has under
their own names ([DIALECT.md §4.1](../../DIALECT.md#41-modules)). Written
only by the lane building this area.

Built:

- `ParticleSystem`, its emitters, painters, affectors and directions that
  Ljós's runtime draws, fourteen types, in `Ljos.Particles`.
- The `QtQuick.Particles` import lowered to `Ljos.Particles` (§6.1).

Remaining:

- Qt's other particle types: a file using one is kept, saying the type is
  not in `Ljos.Particles` yet.

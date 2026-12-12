# Sensors

What a file reads of the device's sensors: Qt's sensors and their
readings, which `Ljos.Sensors` has under their own names
([DIALECT.md §4.1](../../DIALECT.md#41-modules)). Written only by the lane
building this area.

Built:

- `Sensor`, `Accelerometer`, `Gyroscope`, `Magnetometer`, `Compass`,
  `PressureSensor`, `AmbientLightSensor` and `OrientationSensor`, and
  their readings, in `Ljos.Sensors`.
- `start()` typed as the `bool` that says whether the sensor started, so
  a typed script keeps it.
- The `QtSensors` import lowered to `Ljos.Sensors` (§6.1).

Remaining:

- Qt's other sensors, which Ljós's runtime has none of yet.

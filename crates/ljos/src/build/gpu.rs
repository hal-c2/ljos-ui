//! What a program needs a GPU for (features/tooling/gpu-drawing.feature):
//! the places in the files its root reaches that make an object only a GPU
//! draws ([`reach::GPU_TYPES`](super::reach::GPU_TYPES)). A program built
//! without `gl` and `wgpu` is drawn on the processor, which draws all but
//! these.

use std::fmt;

use super::Reach;
use super::reach::GpuPlace;

/// The places of a program only a GPU draws.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Gpu(Vec<GpuPlace>);

impl Gpu {
    /// Those of the files `reach` reaches.
    pub fn of(reach: &Reach) -> Self {
        Self(reach.gpu.iter().cloned().collect())
    }

    /// Each place, by file and line; empty for a program the processor
    /// draws whole.
    pub fn places(&self) -> &[GpuPlace] {
        &self.0
    }
}

impl fmt::Display for Gpu {
    /// `needs the GPU: Main.qml:4:5: ShaderEffect (and 2 more places)`, or
    /// `needs no GPU`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Some((first, rest)) = self.0.split_first() else {
            return f.write_str("needs no GPU");
        };
        write!(f, "needs the GPU: {first}")?;
        match rest.len() {
            0 => Ok(()),
            1 => f.write_str(" (and 1 more place)"),
            more => write!(f, " (and {more} more places)"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(line: u32, type_name: &str) -> GpuPlace {
        GpuPlace {
            file: "Main.qml".to_owned(),
            line,
            column: 5,
            type_name: type_name.to_owned(),
        }
    }

    #[test]
    fn the_line_names_the_first_place_and_counts_the_rest() {
        let line = |places: &[GpuPlace]| {
            let reach = Reach {
                gpu: places.iter().cloned().collect(),
                ..Reach::default()
            };
            Gpu::of(&reach).to_string()
        };
        assert_eq!(line(&[]), "needs no GPU");
        let (first, second, third) = (at(4, "ShaderEffect"), at(9, "View3D"), at(12, "View3D"));
        assert_eq!(
            line(std::slice::from_ref(&second)),
            "needs the GPU: Main.qml:9:5: View3D"
        );
        assert_eq!(
            line(&[second.clone(), first.clone()]),
            "needs the GPU: Main.qml:4:5: ShaderEffect (and 1 more place)"
        );
        assert_eq!(
            line(&[third, second, first]),
            "needs the GPU: Main.qml:4:5: ShaderEffect (and 2 more places)"
        );
    }
}

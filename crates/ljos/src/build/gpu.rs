//! What a program needs a GPU for (features/tooling/gpu-drawing.feature):
//! the places in the files its root reaches that make an object only a GPU
//! draws ([`reach::GPU_TYPES`](super::reach::GPU_TYPES)). A program built
//! without `gl` and `wgpu` is drawn on the processor, which draws all but
//! these, and draws a window that can be seen through over black.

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
        match self.0.split_first() {
            Some((first, rest)) => {
                f.write_str("needs the GPU: ")?;
                counted(first, rest, f)
            }
            None => f.write_str("needs no GPU"),
        }
    }
}

/// The windows of a program that are written to be seen through, which
/// the processor draws over black: the program works without a GPU, and
/// does not look as its author means it to. It holds one at least: `of`
/// gives none for a program with no such window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeeThrough(Vec<GpuPlace>);

impl SeeThrough {
    /// Those of the files `reach` reaches, or none where there is no such
    /// window.
    pub fn of(reach: &Reach) -> Option<Self> {
        let windows = &reach.see_through;
        (!windows.is_empty()).then(|| Self(windows.iter().cloned().collect()))
    }
}

impl fmt::Display for SeeThrough {
    /// `can be seen through: Main.qml:3:1: Window (and 2 more places)`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Some((first, rest)) = self.0.split_first() else {
            debug_assert!(false, "a program with no such window has none");
            return Ok(());
        };
        f.write_str("can be seen through: ")?;
        counted(first, rest, f)
    }
}

/// The first place, and how many more there are.
fn counted(first: &GpuPlace, rest: &[GpuPlace], f: &mut fmt::Formatter<'_>) -> fmt::Result {
    write!(f, "{first}")?;
    match rest.len() {
        0 => Ok(()),
        1 => f.write_str(" (and 1 more place)"),
        more => write!(f, " (and {more} more places)"),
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

    #[test]
    fn a_window_seen_through_is_named_only_where_there_is_one() {
        let mut reach = Reach::default();
        assert_eq!(SeeThrough::of(&reach), None);
        reach.see_through = [at(3, "Window"), at(9, "Window")].into();
        assert_eq!(
            SeeThrough::of(&reach).unwrap().to_string(),
            "can be seen through: Main.qml:3:5: Window (and 1 more place)"
        );
    }
}

//! `ExtendedSceneEnvironment`, a SceneEnvironment with the common
//! post-processing built in.

use ljos::prelude::*;

use crate::SceneEnvironment;

use ljos::item::ljos_3d::qml::defaults::extended_scene_environment as x;
pub(crate) use ljos::item::ljos_3d::qml::enums::glow_blend;

fn extended_environment_enums() -> Vec<(&'static str, Vec<(&'static str, i64)>)> {
    vec![
        (
            "GlowBlendMode",
            vec![
                ("Additive", i64::from(glow_blend::ADDITIVE)),
                ("Screen", i64::from(glow_blend::SCREEN)),
                ("SoftLight", i64::from(glow_blend::SOFT_LIGHT)),
                ("Replace", i64::from(glow_blend::REPLACE)),
            ],
        ),
        (
            "GlowLevel",
            ["One", "Two", "Three", "Four", "Five", "Six", "Seven"]
                .into_iter()
                .zip((0..7).map(|i| 1i64 << i))
                .collect(),
        ),
    ]
}

/// `ExtendedSceneEnvironment`: exposure and white point for the
/// tonemapper, glow and bloom, a lens flare, screen-space reflections and
/// global illumination, depth of field, colour adjustments, a vignette, a
/// look-up table, sharpening, FXAA and dithering, each on by its own
/// property. The scene is drawn in high dynamic range and
/// finished by passes over it whatever is on.
#[derive(Debug, LjosObject)]
#[ljos(
    module = "QtQuick3D.Helpers",
    name = "ExtendedSceneEnvironment",
    extends = SceneEnvironment,
    enums = extended_environment_enums
)]
pub struct ExtendedSceneEnvironment {
    #[ljos(base)]
    pub environment: SceneEnvironment,
    #[ljos(notify)]
    pub exposure: f64,
    #[ljos(notify)]
    pub white_point: f64,
    #[ljos(notify)]
    pub sharpness_amount: f64,
    #[ljos(notify)]
    pub fxaa_enabled: bool,
    #[ljos(notify)]
    pub dithering_enabled: bool,
    #[ljos(notify)]
    pub color_adjustments_enabled: bool,
    #[ljos(notify)]
    pub adjustment_brightness: f64,
    #[ljos(notify)]
    pub adjustment_contrast: f64,
    #[ljos(notify)]
    pub adjustment_saturation: f64,
    #[ljos(notify)]
    pub depth_of_field_enabled: bool,
    #[ljos(notify)]
    pub depth_of_field_focus_distance: f64,
    #[ljos(notify)]
    pub depth_of_field_focus_range: f64,
    /// The blur's radius in pixels, at the most out of focus.
    #[ljos(notify)]
    pub depth_of_field_blur_amount: f64,
    #[ljos(notify)]
    pub glow_enabled: bool,
    #[ljos(notify)]
    pub glow_quality_high: bool,
    /// Kept: each level is scaled up with a linear filter.
    #[ljos(notify)]
    pub glow_use_bicubic_upscale: bool,
    #[ljos(notify)]
    pub glow_strength: f64,
    #[ljos(notify)]
    pub glow_intensity: f64,
    #[ljos(notify)]
    pub glow_bloom: f64,
    #[ljos(notify, rename = "glowHDRMaximumValue")]
    pub glow_hdr_maximum_value: f64,
    #[ljos(notify, rename = "glowHDRMinimumValue")]
    pub glow_hdr_minimum_value: f64,
    #[ljos(notify, rename = "glowHDRScale")]
    pub glow_hdr_scale: f64,
    /// `GlowLevel` flags.
    #[ljos(notify)]
    pub glow_level: i32,
    #[ljos(notify)]
    pub glow_blend_mode: i32,
    #[ljos(notify)]
    pub vignette_enabled: bool,
    #[ljos(notify)]
    pub vignette_strength: f64,
    #[ljos(notify)]
    pub vignette_color: Color,
    #[ljos(notify)]
    pub vignette_radius: f64,
    #[ljos(notify)]
    pub lut_enabled: bool,
    #[ljos(notify)]
    pub lut_size: f64,
    #[ljos(notify)]
    pub lut_filter_alpha: f64,
    #[ljos(notify, object = "Texture")]
    pub lut_texture: Option<ObjectId>,
    #[ljos(notify)]
    pub lens_flare_enabled: bool,
    #[ljos(notify)]
    pub lens_flare_bloom_scale: f64,
    #[ljos(notify)]
    pub lens_flare_bloom_bias: f64,
    #[ljos(notify)]
    pub lens_flare_ghost_dispersal: f64,
    #[ljos(notify)]
    pub lens_flare_ghost_count: i32,
    #[ljos(notify)]
    pub lens_flare_halo_width: f64,
    #[ljos(notify)]
    pub lens_flare_stretch_to_aspect: f64,
    #[ljos(notify)]
    pub lens_flare_distortion: f64,
    #[ljos(notify)]
    pub lens_flare_blur_amount: f64,
    #[ljos(notify)]
    pub lens_flare_apply_dirt_texture: bool,
    #[ljos(notify)]
    pub lens_flare_apply_starburst_texture: bool,
    #[ljos(notify)]
    pub lens_flare_camera_direction: Vector3d,
    #[ljos(notify, object = "Texture")]
    pub lens_flare_lens_color_texture: Option<ObjectId>,
    #[ljos(notify, object = "Texture")]
    pub lens_flare_lens_dirt_texture: Option<ObjectId>,
    #[ljos(notify, object = "Texture")]
    pub lens_flare_lens_starburst_texture: Option<ObjectId>,
    #[ljos(notify)]
    pub ssr_enabled: bool,
    #[ljos(notify)]
    pub ssr_max_steps: i32,
    /// In scene units.
    #[ljos(notify)]
    pub ssr_thickness: f64,
    #[ljos(notify)]
    pub ssgi_enabled: bool,
    #[ljos(notify)]
    pub ssgi_buffer_size_factor: f64,
    #[ljos(notify)]
    pub ssgi_hit_thickness: f64,
    #[ljos(notify)]
    pub ssgi_indirect_light_boost: f64,
    #[ljos(notify)]
    pub ssgi_indirect_light_enabled: bool,
    #[ljos(notify)]
    pub ssgi_sample_count: i32,
    /// A fraction of the view's height.
    #[ljos(notify)]
    pub ssgi_sample_radius: f64,
    /// Feeds the light gathered the frame before back in, so light
    /// bounces more than once over frames.
    #[ljos(notify)]
    pub ssgi_simulated_bounce_enabled: bool,
    #[ljos(notify)]
    pub ssgi_simulated_bounce_factor: f64,
    #[ljos(notify)]
    pub ssgi_slice_count: i32,
}

impl Default for ExtendedSceneEnvironment {
    fn default() -> Self {
        ExtendedSceneEnvironment {
            environment: SceneEnvironment::default(),
            exposure: x::EXPOSURE,
            white_point: x::WHITE_POINT,
            sharpness_amount: x::SHARPNESS_AMOUNT,
            fxaa_enabled: x::FXAA_ENABLED,
            dithering_enabled: x::DITHERING_ENABLED,
            color_adjustments_enabled: x::COLOR_ADJUSTMENTS_ENABLED,
            adjustment_brightness: x::ADJUSTMENT_BRIGHTNESS,
            adjustment_contrast: x::ADJUSTMENT_CONTRAST,
            adjustment_saturation: x::ADJUSTMENT_SATURATION,
            depth_of_field_enabled: x::DEPTH_OF_FIELD_ENABLED,
            depth_of_field_focus_distance: x::DEPTH_OF_FIELD_FOCUS_DISTANCE,
            depth_of_field_focus_range: x::DEPTH_OF_FIELD_FOCUS_RANGE,
            depth_of_field_blur_amount: x::DEPTH_OF_FIELD_BLUR_AMOUNT,
            glow_enabled: x::GLOW_ENABLED,
            glow_quality_high: x::GLOW_QUALITY_HIGH,
            glow_use_bicubic_upscale: false,
            glow_strength: x::GLOW_STRENGTH,
            glow_intensity: x::GLOW_INTENSITY,
            glow_bloom: x::GLOW_BLOOM,
            glow_hdr_maximum_value: x::GLOW_HDR_MAXIMUM_VALUE,
            glow_hdr_minimum_value: x::GLOW_HDR_MINIMUM_VALUE,
            glow_hdr_scale: x::GLOW_HDR_SCALE,
            glow_level: x::GLOW_LEVEL,
            glow_blend_mode: x::GLOW_BLEND_MODE,
            vignette_enabled: x::VIGNETTE_ENABLED,
            vignette_strength: x::VIGNETTE_STRENGTH,
            vignette_color: crate::node::rgba(x::VIGNETTE_COLOR),
            vignette_radius: x::VIGNETTE_RADIUS,
            lut_enabled: x::LUT_ENABLED,
            lut_size: x::LUT_SIZE,
            lut_filter_alpha: x::LUT_FILTER_ALPHA,
            lut_texture: None,
            lens_flare_enabled: x::LENS_FLARE_ENABLED,
            lens_flare_bloom_scale: x::LENS_FLARE_BLOOM_SCALE,
            lens_flare_bloom_bias: x::LENS_FLARE_BLOOM_BIAS,
            lens_flare_ghost_dispersal: x::LENS_FLARE_GHOST_DISPERSAL,
            lens_flare_ghost_count: x::LENS_FLARE_GHOST_COUNT,
            lens_flare_halo_width: x::LENS_FLARE_HALO_WIDTH,
            lens_flare_stretch_to_aspect: x::LENS_FLARE_STRETCH_TO_ASPECT,
            lens_flare_distortion: x::LENS_FLARE_DISTORTION,
            lens_flare_blur_amount: x::LENS_FLARE_BLUR_AMOUNT,
            lens_flare_apply_dirt_texture: x::LENS_FLARE_APPLY_DIRT_TEXTURE,
            lens_flare_apply_starburst_texture: x::LENS_FLARE_APPLY_STARBURST_TEXTURE,
            lens_flare_camera_direction: {
                let [x, y, z] = x::LENS_FLARE_CAMERA_DIRECTION;
                Vector3d { x, y, z }
            },
            lens_flare_lens_color_texture: None,
            lens_flare_lens_dirt_texture: None,
            lens_flare_lens_starburst_texture: None,
            ssr_enabled: x::SSR_ENABLED,
            ssr_max_steps: x::SSR_MAX_STEPS,
            ssr_thickness: x::SSR_THICKNESS,
            ssgi_enabled: x::SSGI_ENABLED,
            ssgi_buffer_size_factor: x::SSGI_BUFFER_SIZE_FACTOR,
            ssgi_hit_thickness: x::SSGI_HIT_THICKNESS,
            ssgi_indirect_light_boost: x::SSGI_INDIRECT_LIGHT_BOOST,
            ssgi_indirect_light_enabled: x::SSGI_INDIRECT_LIGHT_ENABLED,
            ssgi_sample_count: x::SSGI_SAMPLE_COUNT,
            ssgi_sample_radius: x::SSGI_SAMPLE_RADIUS,
            ssgi_simulated_bounce_enabled: x::SSGI_SIMULATED_BOUNCE_ENABLED,
            ssgi_simulated_bounce_factor: x::SSGI_SIMULATED_BOUNCE_FACTOR,
            ssgi_slice_count: x::SSGI_SLICE_COUNT,
        }
    }
}

use archforge_shell_api::ux::LIGHT;
use egui::Color32;

macro_rules! implements {
    ($kind:ty: $($wanted:tt)+) => {{
        #[allow(dead_code)]
        struct Asked<T>(std::marker::PhantomData<T>);
        #[allow(dead_code)]
        trait Otherwise {
            fn answer() -> bool {
                false
            }
        }
        impl<T> Otherwise for Asked<T> {}
        #[allow(dead_code)]
        impl<T: $($wanted)+> Asked<T> {
            fn answer() -> bool {
                true
            }
        }
        Asked::<$kind>::answer()
    }};
}

mod without_a_constructor {
    #[allow(non_snake_case)]
    pub fn Colour(_: egui::Color32) -> &'static str {
        "the crate gives no constructor"
    }
}

#[test]
fn a_colour_becomes_eguis_colour() {
    let text: Color32 = LIGHT.text.into();
    assert_eq!(text, Color32::from_rgb(0x1B, 0x2B, 0x3C));
}

#[test]
fn a_colour_cannot_be_built_outside_the_crate() {
    #[allow(unused_imports)]
    use archforge_shell_api::ux::*;
    use without_a_constructor::*;
    assert_eq!(Colour(Color32::RED), "the crate gives no constructor");
}

#[test]
fn eguis_colour_does_not_become_a_colour() {
    assert!(implements!(archforge_shell_api::ux::Colour: Into<Color32>));
    assert!(!implements!(Color32: Into<archforge_shell_api::ux::Colour>));
}

//! Layer input shortcuts, independent of the title's bindings and the renderer.
pub(crate) fn capture_key(vk: u32, repeated: bool, native_mouse: bool, menu_open: bool) -> bool {
    vk == 0x75 && !repeated && native_mouse && !menu_open
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::gameinput::{KeyState, PadState, PADS, menu_input_with};

    #[test]
    fn capture_is_f6_and_never_steals_overlay_or_diagnostic_keys() {
        assert!(capture_key(0x75, false, true, false));
        for vk in [0x76, 0x77, 0x78, 0x79] {
            assert!(!capture_key(vk, false, true, false));
        }
        assert!(!capture_key(0x75, true, true, false));
        assert!(!capture_key(0x75, false, false, false));
        assert!(!capture_key(0x75, false, true, true));
    }

    #[test]
    fn open_menu_receives_keyboard_navigation_and_blocks_the_title() {
        let keys = [0x28, 0x0d, 0x1b].map(|virtual_key| KeyState { virtual_key, ..Default::default() }).to_vec();
        let mut pads = [None; PADS];
        pads[0] = Some(PadState { left_x: 1.0, ..Default::default() });
        let (pads, title_keys) = menu_input_with(pads, keys, |held, anything| {
            use crate::settings;
            assert!(anything);
            assert_eq!(held & (settings::DOWN | settings::CONFIRM | settings::BACK), settings::DOWN | settings::CONFIRM | settings::BACK);
            true
        });
        assert!(title_keys.is_empty());
        assert_eq!(pads[0], Some(PadState::default()));
    }

    #[test]
    fn closed_menu_preserves_gameplay_keys_and_release_poll() {
        let keys = vec![KeyState { virtual_key: b'W', ..Default::default() }];
        let (_, title_keys) = menu_input_with([None; PADS], keys, |held, anything| {
            assert_eq!(held, 0);
            assert!(anything);
            false
        });
        assert_eq!(title_keys[0].virtual_key, b'W');
        let (_, title_keys) = menu_input_with([None; PADS], Vec::new(), |held, anything| {
            assert_eq!(held, 0);
            assert!(!anything);
            false
        });
        assert!(title_keys.is_empty());
    }
}

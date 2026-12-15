// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Text translation for the external UI only; title key samples are unchanged.
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetKeyState,GetKeyboardLayout,MapVirtualKeyExW,ToUnicodeEx,MAPVK_VK_TO_VSC_EX};
use windows_sys::Win32::UI::WindowsAndMessaging::{GetForegroundWindow,GetWindowThreadProcessId};

pub(in crate::romevi_host) fn encode(keys:&[u32])->Vec<u32>{
    let mut state=[0u8;256];
    for key in keys{state[(key&255) as usize]|=0x80;}
    for (generic,left,right) in [(0x10,0xa0,0xa1),(0x11,0xa2,0xa3),(0x12,0xa4,0xa5)]{state[generic]|=state[left]|state[right];}
    // SAFETY: user32 keyboard queries; the resulting state remains stack-owned.
    let layout=unsafe{
        state[0x14]|=u8::from(GetKeyState(0x14)&1!=0);
        state[0x90]|=u8::from(GetKeyState(0x90)&1!=0);
        // The polling worker need not share the foreground window's layout.
        let thread=GetWindowThreadProcessId(GetForegroundWindow(),std::ptr::null_mut());
        GetKeyboardLayout(thread)
    };
    encode_with(keys,|key|{
        let mut text=[0u16;8];
        // SAFETY: initialized, correctly sized local buffers; flag4 preserves
        // the OS dead-key state so polling the UI cannot alter title input.
        let count=unsafe{ToUnicodeEx(key,MapVirtualKeyExW(key,MAPVK_VK_TO_VSC_EX,layout),state.as_ptr(),text.as_mut_ptr(),8,4,layout)};
        let text=text.get(..usize::try_from(count).ok()?)?;
        char::decode_utf16(text.iter().copied()).next()?.ok()
    })
}
fn encode_with(keys:&[u32],mut translate:impl FnMut(u32)->Option<char>)->Vec<u32>{
    keys.iter().map(|key|{
        if key>>8!=0{return *key;}
        translate(key&255).map_or(*key,|ch|(key&255)|(u32::from(ch)<<8))
    }).collect()
}
#[cfg(test)]mod tests{
    use super::*;
    #[test]fn zero_character_samples_receive_ui_text_without_changing_title_keys(){
        // Given the title's virtual-key-only samples.
        let keys=[u32::from(b'S'),0x10];
        // When the UI receives translated characters.
        let encoded=encode_with(&keys,|key|(key==u32::from(b'S')).then_some('s'));
        // Then text is available to the UI while the original samples stay intact.
        assert_eq!(encoded,[(u32::from('s')<<8)|u32::from(b'S'),0x10]);assert_eq!(keys,[u32::from(b'S'),0x10]);
    }
    #[test]fn existing_characters_are_preserved(){
        // Given a sample already translated by the input source.
        let keys=[(u32::from('§')<<8)|0xdc];
        // When the UI adds text for untranslated samples.
        let encoded=encode_with(&keys,|_|panic!("must preserve existing text"));
        // Then the supplied Unicode character remains unchanged.
        assert_eq!(encoded,keys);
    }
}

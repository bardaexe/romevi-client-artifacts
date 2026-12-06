//! Custom output sizes can leave the console's fixed render pool underused.
//! Keep the unsigned overuse check; relax only its near-full utilization bound.

const IMAGE: &str = "b99f876b74d4a77f03af5f878223b27bd647b5c35a79d5decd9f716504239e93";
const CHECK: usize = 0x0247_af25;
// cmp rax, 0x1fffff; jbe +1; int3. The branch and trap are retained.
const ORIGINAL: [u8; 9] = [0x48, 0x3d, 0xff, 0xff, 0x1f, 0, 0x76, 1, 0xcc];
// The original allocator reserves 64 MiB or 82 MiB. A smaller output can leave
// 34 MiB unused (observed), which is valid; unsigned underflow still traps.
const MAX_POOL: u32 = 0x0520_0000;
const REPLACEMENT: [u8; 9] = [0x48, 0x3d, 0, 0, 0x20, 5, 0x76, 1, 0xcc];

fn requested(image: &str, output: Option<(u32, u32)>) -> bool {
    image == IMAGE && output.is_some_and(|(width, height)|
        (1280..=3840).contains(&width) && (720..=2160).contains(&height))
}

/// # Safety
/// `base` is the mapped image identified by `image`; title threads are stopped.
pub unsafe fn install(image: &str, base: usize, output: Option<(u32, u32)>) -> Result<(), String> {
    if !requested(image, output) { return Ok(()); }
    let address = base.checked_add(CHECK).ok_or("resolution pool address overflow")?;
    // SAFETY: caller supplies the stopped, mapped exact image. patch compares
    // all nine instruction bytes before writing the same-length replacement.
    unsafe { larp_loader::patch(address, &ORIGINAL, &REPLACEMENT) }
        .map_err(|error| format!("custom-resolution render pool check differs: {error}"))?;
    tracing::info!(?output, maximum_unused_bytes=MAX_POOL,
        "custom resolution: allow unused fixed render-pool capacity; overuse trap retained");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn accepts(instructions: &[u8; 9], remaining: u64) -> bool {
        let bound = u32::from_le_bytes(instructions[2..6].try_into().unwrap());
        remaining <= u64::from(bound)
    }

    #[test]
    fn lower_resolution_unused_capacity_passes_without_allowing_pool_underflow() {
        // Recorded restart dump: the renderer had 34 MiB unused in its fixed
        // pool; the console's utilization check trapped at 2 MiB.
        let observed_unused = 0x0220_0000;
        assert!(!accepts(&ORIGINAL, observed_unused));
        assert!(accepts(&REPLACEMENT, observed_unused));
        assert!(accepts(&REPLACEMENT, u64::from(MAX_POOL)));
        assert!(!accepts(&REPLACEMENT, u64::from(MAX_POOL) + 1));
        assert!(!accepts(&REPLACEMENT, u64::MAX - 4095));
        assert_eq!(&ORIGINAL[6..], &REPLACEMENT[6..]);
    }

    #[test]
    fn native_resolution_and_other_images_are_untouched() {
        assert!(!requested(IMAGE, None));
        assert!(!requested("other image", Some((2560, 1440))));
        assert!(!requested(IMAGE, Some((7680, 4320))));
        assert!(requested(IMAGE, Some((2560, 1440))));
    }
}

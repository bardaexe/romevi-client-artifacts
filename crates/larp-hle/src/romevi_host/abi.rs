// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Host-only ABI: no networking, Lua, game offsets or Rust-owned data in CND.
#[repr(C)]
#[derive(Clone,Copy,Debug)]
pub struct Regs {
    pub r11:u64,pub r10:u64,pub r9:u64,pub r8:u64,pub rdx:u64,
    pub rcx:u64,pub rax:u64,pub flags:u64,pub ret:u64,
}
pub type Before=unsafe extern "C" fn(*mut Regs);
#[repr(C)]
#[derive(Clone,Copy)]
pub struct HostV1 {
    pub version:u32,
    pub size:u32,
    pub image_base:u64,
    pub image_size:u64,
    pub image_blake3:[u8;32],
    pub read:unsafe extern "C" fn(u64,*mut u8,usize)->u32,
    pub hook:unsafe extern "C" fn(u64,*const u8,usize,Before)->i32,
    pub redirect:unsafe extern "C" fn(u64,u64,Before)->i32,
    pub replace:unsafe extern "C" fn(u64,u64,u64)->i32,
    pub native_ui:extern "C" fn()->u32,
}
pub const HOST_VERSION:u32=1;
const _:()=assert!(std::mem::size_of::<Regs>()==72);
const _:()=assert!(std::mem::size_of::<HostV1>()==96);

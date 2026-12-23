// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Optional external-framework bootstrap. No multiplayer or Lua implementation.
use std::{path::Path,sync::{Mutex,OnceLock,atomic::{AtomicBool,Ordering}}};
use windows_sys::Win32::System::{Diagnostics::Debug::ReadProcessMemory,LibraryLoader::{LoadLibraryW,GetProcAddress},Threading::GetCurrentProcess};
mod abi;
mod ui;
mod input_hook;
mod storage;
pub use storage::prepare as prepare_storage;
pub use ui::{capturing,pointer_capturing,input,active,wheel};
pub use input_hook::{active as input_hook_active,cursor as input_hook_cursor,input as input_hook,Pad as InputHookPad};
use abi::{HostV1,Before};
static REGION:OnceLock<(usize,usize)>=OnceLock::new();
static REGISTERING:AtomicBool=AtomicBool::new(false);
static INSTALL:Mutex<()>=Mutex::new(());

/// # Safety
/// The mapped image has been bound, and no title thread has started.
pub unsafe fn install(base:usize,size:u32,hash:&str)->Result<(),String> {
    if std::env::var("ROMEVI_ENABLED").as_deref()!=Ok("1") {return Ok(());}
    let path=std::env::var_os("ROMEVI_CLIENT_DLL").ok_or("ROMEVI_CLIENT_DLL is required")?;
    if !Path::new(&path).is_absolute() {return Err("ROME VI client DLL path must be absolute".into());}
    let path=Path::new(&path).canonicalize().map_err(|error|error.to_string())?;
    let mut image_blake3=[0;32];
    if hash.len()!=64 {return Err("invalid original executable hash".into());}
    for (index,slot) in image_blake3.iter_mut().enumerate() {
        *slot=u8::from_str_radix(&hash[index*2..index*2+2],16).map_err(|error|error.to_string())?;
    }
    REGION.set((base,usize::try_from(size).map_err(|error|error.to_string())?)).map_err(|_|"ROME VI host already attached")?;
    let path=path.as_os_str().to_string_lossy().encode_utf16().chain([0]).collect::<Vec<_>>();
    // SAFETY: explicit owner-selected native module. Keep it loaded for process
    // lifetime, including on failure: registered hooks may point into the module.
    let module=unsafe {LoadLibraryW(path.as_ptr())};
    if module.is_null() {return Err(std::io::Error::last_os_error().to_string());}
    // SAFETY: NUL-terminated export; versioned ABI below defines its signature.
    let symbol=unsafe {GetProcAddress(module,c"romevi_attach_host_v1".as_ptr().cast())}.ok_or("ROME VI client entry export missing")?;
    type Attach=unsafe extern "C" fn(*const HostV1)->i32;
    // SAFETY: trusted DLL must implement the named HostV1 ABI entry point.
    let attach=unsafe {std::mem::transmute::<unsafe extern "system" fn()->isize,Attach>(symbol)};
    let host=HostV1 {version:abi::HOST_VERSION,size:u32::try_from(std::mem::size_of::<HostV1>()).map_err(|error|error.to_string())?,image_base:u64::try_from(base).map_err(|error|error.to_string())?,image_size:u64::from(size),image_blake3,read,hook,redirect,replace,native_ui};
    // SAFETY: optional independent storage ABI; title threads remain stopped.
    let storage_symbol=unsafe {GetProcAddress(module,c"romevi_storage_context_v1".as_ptr().cast())};
    if let Some(symbol)=storage_symbol {
        type Storage=unsafe extern "C" fn(u32,*const u8,usize)->i32;
        // SAFETY: the named export consumes a borrowed UTF-8 scope synchronously.
        let notify=unsafe {std::mem::transmute::<unsafe extern "system" fn()->isize,Storage>(symbol)};
        let world=storage::world().unwrap_or("");
        // SAFETY: initialized scope bytes live throughout this call.
        if unsafe {notify(u32::from(storage::world().is_some()),world.as_ptr(),world.len())}!=0{return Err("framework rejected storage context".into());}
    }else if storage::world().is_some(){return Err("framework lacks isolated storage context support".into());}
    REGISTERING.store(true,Ordering::Release);
    // SAFETY: initialized host table is borrowed synchronously; module copies it.
    let result=unsafe {attach(&host)};
    REGISTERING.store(false,Ordering::Release);
    if result!=0 {return Err(format!("ROME VI client attachment failed ({result}); see framework log"));}
    // SAFETY: same retained module and versioned UI export; no library unload.
    if let Some(symbol)=unsafe {GetProcAddress(module,c"romevi_ui_v1".as_ptr().cast())} {
        // SAFETY: this named export has the input/span ABI declared by ui.rs.
        let input=unsafe {std::mem::transmute::<unsafe extern "system" fn()->isize,unsafe extern "C" fn(*const u32,usize,u32,u32,*mut u8,usize)->isize>(symbol)};
        ui::install(input)?;
    }
    // SAFETY: optional independent UI ABI, retained for process lifetime.
    if let Some(symbol)=unsafe {GetProcAddress(module,c"romevi_ui_bitmap_v1".as_ptr().cast())} {
        // SAFETY: the named export implements the documented bitmap span ABI.
        let callback=unsafe {std::mem::transmute::<unsafe extern "system" fn()->isize,ui::BitmapCallback>(symbol)};
        ui::install_bitmap(callback)?;
    }
    // SAFETY: optional independent input and present hooks, retained for process lifetime.
    if let Some(symbol)=unsafe {GetProcAddress(module,c"romevi_input_v1".as_ptr().cast())} {
        // SAFETY: the named export implements the input ABI input_hook.rs documents.
        let callback=unsafe {std::mem::transmute::<unsafe extern "system" fn()->isize,input_hook::Callback>(symbol)};
        input_hook::install(callback)?;
    }
    if let Some(symbol)=unsafe {GetProcAddress(module,c"romevi_present_v1".as_ptr().cast())} {
        // SAFETY: the named export implements the frame ABI larp_gpu::present_hook documents.
        let callback=unsafe {std::mem::transmute::<unsafe extern "system" fn()->isize,larp_gpu::present_hook::Callback>(symbol)};
        larp_gpu::present_hook::install(callback)?;
    }
    tracing::info!("external ROME VI framework attached");Ok(())
}
fn inside(address:u64,length:usize)->Option<usize> {
    let (base,size)=*REGION.get()?;
    let address=usize::try_from(address).ok()?;
    (address>=base && address.checked_add(length)?<=base.checked_add(size)?).then_some(address)
}
unsafe extern "C" fn read(address:u64,output:*mut u8,length:usize)->u32 {
    if output.is_null() || length>1024*1024 {return 0;}
    let Ok(address)=usize::try_from(address) else {return 0;};
    let mut copied=0;
    // SAFETY: ABI caller provides writable output. ReadProcessMemory safely
    // refuses unmapped addresses; no raw source pointer is dereferenced in Rust.
    let ok=unsafe {ReadProcessMemory(GetCurrentProcess(),address as *const _,output.cast(),length,&mut copied)};
    u32::from(ok!=0 && copied==length)
}
unsafe extern "C" fn hook(address:u64,expected:*const u8,length:usize,before:Before)->i32 {
    let Ok(_guard)=INSTALL.lock() else {return -1;};
    if !REGISTERING.load(Ordering::Acquire) || expected.is_null() || !(5..=64).contains(&length) {return -1;}
    let Some(address)=inside(address,length) else {return -1;};
    // SAFETY: trusted ABI caller provides readable expected bytes; title stopped.
    let bytes=unsafe {std::slice::from_raw_parts(expected,length)};
    // SAFETY: byte/bounds checks and the stopped-title registration window apply.
    let callback=unsafe {std::mem::transmute::<Before,larp_loader::callhook::Before>(before)};
    if unsafe {larp_loader::callhook::hook_entry(address,bytes,callback)}.is_ok(){0}else{-1}
}
unsafe extern "C" fn redirect(site:u64,target:u64,before:Before)->i32 {
    let Ok(_guard)=INSTALL.lock() else {return -1;};
    if !REGISTERING.load(Ordering::Acquire) {return -1;}
    let (Some(site),Some(target))=(inside(site,5),inside(target,1)) else {return -1;};
    // SAFETY: register layouts are repr(C), nine u64s in the documented order.
    let callback=unsafe {std::mem::transmute::<Before,larp_loader::callhook::Before>(before)};
    // SAFETY: loader verifies the original call and title execution is stopped.
    if unsafe {larp_loader::callhook::redirect_call(site,target,callback)}.is_ok(){0}else{-1}
}
unsafe extern "C" fn replace(site:u64,target:u64,replacement:u64)->i32 {
    let Ok(_guard)=INSTALL.lock() else {return -1;};
    if !REGISTERING.load(Ordering::Acquire) {return -1;}
    let (Some(site),Some(target),Ok(replacement))=(inside(site,5),inside(target,1),usize::try_from(replacement)) else {return -1;};
    // SAFETY: loader verifies original target; trusted DLL supplies matching ABI.
    if unsafe {larp_loader::callhook::replace_call(site,target,replacement)}.is_ok(){0}else{-1}
}
/// The title's own UI for the framework: bit 0 a menu, pause, the map or
/// the layer's (F10) or framework's UI has the mouse; bit 1 the map; bit 2
/// the weapon/radio wheel. A UI with the mouse hides the map and the wheel.
extern "C" fn native_ui()->u32 {
    let ui_open=crate::modules::gameinput::f10_open() || ui::pointer_capturing();
    let map=!ui_open && crate::mouselook::map_active();
    let wheel=!ui_open && !map && crate::mouselook::radial_wheel_active();
    let menu=ui_open || map || crate::mouselook::menu_or_paused().is_some();
    u32::from(menu) | (u32::from(map)<<1) | (u32::from(wheel)<<2)
}

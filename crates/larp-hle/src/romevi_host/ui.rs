// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Generic bitmap/text and input bridge. Product UI stays in the external DLL.
use std::sync::{Mutex,OnceLock,atomic::{AtomicBool,Ordering}};
use larp_gpu::overlay::{self,Band,Panel,Row,Span,Tone};
mod bitmap;
pub(super) mod keyboard;
pub(super) use bitmap::install as install_bitmap;
pub(super) use bitmap::Callback as BitmapCallback;
pub fn wheel(delta:i16){if super::input_hook::pointer_capturing(){super::input_hook::wheel(delta);}else if pointer_capturing(){bitmap::wheel(delta);}}
type Input=unsafe extern "C" fn(*const u32,usize,u32,u32,*mut u8,usize)->isize;
static INPUT:OnceLock<Input>=OnceLock::new();
static CAPTURING:AtomicBool=AtomicBool::new(false);
static POINTER_CAPTURING:AtomicBool=AtomicBool::new(false);
static PREVIOUS:Mutex<Option<String>>=Mutex::new(None);
static POINTER:Mutex<Option<(i32,i32)>>=Mutex::new(None);
pub(super) fn install(input:Input)->Result<(),String>{INPUT.set(input).map_err(|_|"Framework UI already registered".into())}
pub fn capturing()->bool{CAPTURING.load(Ordering::Acquire) || super::input_hook::capturing()}
pub fn pointer_capturing()->bool{POINTER_CAPTURING.load(Ordering::Acquire) || super::input_hook::pointer_capturing()}
fn capture(pointer:bool,keys:bool){POINTER_CAPTURING.store(pointer,Ordering::Release);CAPTURING.store(keys,Ordering::Release);}
pub fn active()->bool{INPUT.get().is_some()}
pub fn input(keys:&[u32],pads:u32,blocked:bool)->bool {
    let Some(input)=INPUT.get() else{return false;};
    let mut keys=keyboard::encode(keys);let mut flags=u32::from(blocked);
    let mut pointer=(-1,-1,0,0);
    use windows_sys::Win32::{Foundation::{POINT,RECT},Graphics::Gdi::ScreenToClient,UI::{Input::KeyboardAndMouse::GetAsyncKeyState,WindowsAndMessaging::{GetForegroundWindow,GetWindowThreadProcessId,GetCursorPos,GetClientRect}},System::Threading::GetCurrentProcessId};
    // SAFETY: user32 writes initialized local structures. Only the foreground
    // window belonging to this process may provide framework mouse actions.
    unsafe {
        let window=GetForegroundWindow();let mut pid=0;
        GetWindowThreadProcessId(window,&mut pid);
        if pid!=GetCurrentProcessId(){flags|=2;}
        else {
            let mut point=POINT{x:0,y:0};let mut rect=RECT::default();
            let left=GetAsyncKeyState(1)<0;let right=GetAsyncKeyState(2)<0;
            if pointer_capturing(){if left{keys.push(1);}if right{keys.push(2);}}
            if GetCursorPos(&mut point)!=0 && ScreenToClient(window,&mut point)!=0 && GetClientRect(window,&mut rect)!=0 {
                pointer=(point.x,point.y,rect.right.max(0) as u32,rect.bottom.max(0) as u32);
                if let Ok(mut previous)=POINTER.try_lock() {
                    let moved=previous.as_ref()!=Some(&(point.x,point.y));*previous=Some((point.x,point.y));
                    if !bitmap::active() && (moved || left) {
                        if let (Ok(x),Ok(y),Ok(w),Ok(h))=(u32::try_from(point.x),u32::try_from(point.y),u32::try_from(rect.right),u32::try_from(rect.bottom)) {
                            if let Some(row)=overlay::middle_row_at(x,y,w,h).and_then(|row|u32::try_from(row).ok()){keys.push(0xe2|((row+1)<<8));}
                        }
                    }
                }
            }
        }
    }
    if let Some(capture)=bitmap::call(bitmap::Input{size:std::mem::size_of::<bitmap::Input>() as u32,version:1,keys:keys.as_ptr(),count:keys.len(),pads,flags,x:pointer.0,y:pointer.1,width:pointer.2,height:pointer.3,dpi:overlay::ui_dpi(),wheel:0}){return capture;}
    let mut buffer=[0u8;16384];
    // SAFETY: retained DLL supplies this ABI; both owned spans stay live and
    // disjoint for this synchronous call and no pointer may be retained.
    let result=unsafe {input(keys.as_ptr(),keys.len(),pads,flags,buffer.as_mut_ptr(),buffer.len())};
    if result==-2{return capturing();}
    let capture=result>=0;self::capture(capture,capture);
    let Ok(mut previous)=PREVIOUS.try_lock() else{return capture;};
    if result<=0 {
        if previous.take().is_some(){overlay::hide();}
        return capture;
    }
    drop(previous);
    if !usize::try_from(result).ok().and_then(|length|buffer.get(..length)).is_some_and(text){self::capture(false,false);return false;}
    capture
}
fn text(bytes:&[u8])->bool {
    let Ok(text)=std::str::from_utf8(bytes) else{return false;};
    let Ok(mut previous)=PREVIOUS.try_lock() else{return false;};
    if previous.as_deref()==Some(text){return true;}
    let rows=text.lines().take(40).map(|line| {
        let (band,tone,text)=match line.as_bytes().first() {
            Some(b'@')=>(Band::Head,Tone::Heading,&line[1..]),
            Some(b'#')=>(Band::Title,Tone::Heading,&line[1..]),
            Some(b'>')=>(Band::Selected,Tone::Text,&line[1..]),
            Some(b'!')=>(Band::Plain,Tone::Value,&line[1..]),
            Some(b'-') if line.len()==1=>(Band::Rule,Tone::Dim,""),
            _=>(Band::Plain,Tone::Text,line),
        };
        Row {band,spans:vec![Span {column:2,text:text.chars().take(96).collect(),tone}]}
    }).collect();
    overlay::show(Panel {columns:100,rows});*previous=Some(text.into());true
}

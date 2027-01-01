//! Standalone Win32 fixture for tools/workspace-test.py. No user input.
#![windows_subsystem="windows"]
use std::{ptr::null_mut,ffi::c_void};
type H=*mut c_void;
#[link(name="user32")]
unsafe extern "system"{
    fn CreateWindowExW(ex:u32,class:*const u16,title:*const u16,style:u32,x:i32,y:i32,w:i32,h:i32,owner:H,menu:H,instance:H,data:H)->H;
    fn GetMessageW(m:*mut usize,h:H,lo:u32,hi:u32)->i32;
    fn DispatchMessageW(m:*const usize)->isize;
    fn IsWindow(h:H)->i32;
    fn SetProcessDpiAwarenessContext(h:isize)->i32;
}
fn main(){
    assert_eq!(std::env::args().len(),1);
    let exe=std::env::current_exe().unwrap();
    if exe.file_name().unwrap()=="activation.exe"{
        std::fs::write(exe.with_file_name("activated.txt"),b"ok").unwrap();
        return;
    }
    let title:Vec<u16>=exe.file_stem().unwrap().to_str().unwrap().encode_utf16().chain([0]).collect();
    let class:Vec<u16>="STATIC".encode_utf16().chain([0]).collect();
    unsafe{
        SetProcessDpiAwarenessContext(-4);
        let null=null_mut();
        let win=CreateWindowExW(0,class.as_ptr(),title.as_ptr(),0x10cf0000,90,140,300,210,null,null,null,null);
        assert!(!win.is_null());
        let mut msg=[0usize;12];
        while IsWindow(win)!=0 && GetMessageW(msg.as_mut_ptr(),null,0,0)>0{DispatchMessageW(msg.as_ptr());}
    }
}

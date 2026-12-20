//! whoami — 当前用户名、域名与 SID

use crate::ffi;
use crate::util::*;

pub fn run() {
    // 用户名
    let mut size: ffi::DWORD = 256;
    let mut buf = vec![0u16; size as usize];
    let user_ok = unsafe { ffi::GetUserNameW(buf.as_mut_ptr(), &mut size) } != 0;
    let user = if user_ok {
        wbuf(&buf)
    } else {
        "-".into()
    };

    // DOMAIN\user (SamCompatible)
    let mut size2: ffi::DWORD = 512;
    let mut buf2 = vec![0u16; size2 as usize];
    let full_ok =
        unsafe { ffi::GetUserNameExW(ffi::NameSamCompatible, buf2.as_mut_ptr(), &mut size2) } != 0;
    let full = if full_ok { wbuf(&buf2) } else { user.clone() };

    // SID
    let account_w = wide(&full);
    let mut sid_buf = [0u8; 68]; // SECURITY_MAX_SID_SIZE = 68
    let mut sid_len = sid_buf.len() as ffi::DWORD;
    let mut domain = [0u16; 256];
    let mut domain_len = domain.len() as ffi::DWORD;
    let mut use_type: ffi::DWORD = 0;
    let sid_ok = unsafe {
        ffi::LookupAccountNameW(
            std::ptr::null(),
            account_w.as_ptr(),
            sid_buf.as_mut_ptr() as *mut _,
            &mut sid_len,
            domain.as_mut_ptr(),
            &mut domain_len,
            &mut use_type,
        )
    } != 0;
    let sid_str = if sid_ok {
        let mut out: *mut u16 = std::ptr::null_mut();
        if unsafe { ffi::ConvertSidToStringSidW(sid_buf.as_ptr() as *const _, &mut out) } != 0
            && !out.is_null()
        {
            let s = unsafe { wstr(out) };
            unsafe { ffi::LocalFree(out as ffi::HANDLE) };
            s
        } else {
            "-".into()
        }
    } else {
        "-".into()
    };

    let computer = {
        let mut n: ffi::DWORD = 256;
        let mut b = vec![0u16; n as usize];
        if unsafe {
            ffi::GetComputerNameExW(
                ffi::COMPUTER_NAME_PHYSICAL_DNS_HOST,
                b.as_mut_ptr(),
                &mut n,
            )
        } != 0
        {
            wbuf(&b)
        } else {
            "-".into()
        }
    };

    println!();
    println!("\x1b[1m== 当前账户 ==\x1b[0m");
    println!("  用户名    : {user}");
    println!("  完整账户  : {full}");
    println!("  SID       : {sid_str}");
    println!("  计算机    : {computer}");
    println!();
}

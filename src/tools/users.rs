//! users — 本地用户与组管理 (netapi32: NetUser*/NetLocalGroup*)

use crate::platform::windows::ffi;
use crate::util::wide;

#[derive(Clone)]
pub struct UserRow {
    pub name: String,
    pub comment: String,
    pub flags: u32,
}

#[derive(Clone)]
pub struct GroupRow {
    pub name: String,
    pub comment: String,
}

pub struct MemberRow {
    /// `域\账户` 或 `账户`
    pub account: String,
}

/// 账户状态文本
pub fn user_state(flags: u32) -> &'static str {
    if flags & ffi::UF_ACCOUNTDISABLE != 0 {
        "已禁用"
    } else {
        "正常"
    }
}

fn net_err(st: u32, ctx: &str) -> String {
    match st {
        5 => format!("{ctx}失败: 需要管理员权限"),
        2221 => format!("{ctx}失败: 用户不存在"),
        2224 => format!("{ctx}失败: 用户已存在"),
        2245 => format!("{ctx}失败: 组已存在"),
        2202 | 87 => format!("{ctx}失败: 参数无效"),
        1726 => format!("{ctx}失败: 远程调用失败"),
        _ => format!("{ctx}失败 (代码 {st})"),
    }
}

/// UTF-16 指针 → String (null 安全)
fn wstr(p: *const u16) -> String {
    if p.is_null() {
        return String::new();
    }
    let mut len = 0usize;
    unsafe {
        while *p.add(len) != 0 && len < 4096 {
            len += 1;
        }
        String::from_utf16_lossy(std::slice::from_raw_parts(p, len))
    }
}

/// 本地用户列表 (含已禁用账户)
pub fn list_users() -> Result<Vec<UserRow>, String> {
    let mut out = Vec::new();
    let mut resume: ffi::DWORD_PTR = 0;
    loop {
        let mut buf: *mut u8 = std::ptr::null_mut();
        let mut read: ffi::DWORD = 0;
        let mut total: ffi::DWORD = 0;
        let st = unsafe {
            ffi::NetUserEnum(
                std::ptr::null(),
                1, // USER_INFO_1: name / comment / flags
                0,
                &mut buf,
                ffi::MAX_PREFERRED_LENGTH,
                &mut read,
                &mut total,
                &mut resume,
            )
        };
        if st != 0 && st != ffi::ERROR_MORE_DATA {
            if !buf.is_null() {
                unsafe { ffi::NetApiBufferFree(buf as *mut _) };
            }
            return Err(net_err(st, "枚举本地用户"));
        }
        if !buf.is_null() {
            for i in 0..read as usize {
                let p = unsafe { &*(buf as *const ffi::USER_INFO_1).add(i) };
                out.push(UserRow {
                    name: wstr(p.usri1_name),
                    comment: wstr(p.usri1_comment),
                    flags: p.usri1_flags,
                });
            }
            unsafe { ffi::NetApiBufferFree(buf as *mut _) };
        }
        if st != ffi::ERROR_MORE_DATA {
            break;
        }
    }
    out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    Ok(out)
}

/// 本地组列表
pub fn list_groups() -> Result<Vec<GroupRow>, String> {
    let mut out = Vec::new();
    let mut resume: ffi::DWORD_PTR = 0;
    loop {
        let mut buf: *mut u8 = std::ptr::null_mut();
        let mut read: ffi::DWORD = 0;
        let mut total: ffi::DWORD = 0;
        let st = unsafe {
            ffi::NetLocalGroupEnum(
                std::ptr::null(),
                1, // LOCALGROUP_INFO_1: name / comment
                &mut buf,
                ffi::MAX_PREFERRED_LENGTH,
                &mut read,
                &mut total,
                &mut resume,
            )
        };
        if st != 0 && st != ffi::ERROR_MORE_DATA {
            if !buf.is_null() {
                unsafe { ffi::NetApiBufferFree(buf as *mut _) };
            }
            return Err(net_err(st, "枚举本地组"));
        }
        if !buf.is_null() {
            for i in 0..read as usize {
                let p = unsafe { &*(buf as *const ffi::LOCALGROUP_INFO_1).add(i) };
                out.push(GroupRow {
                    name: wstr(p.lgrmi1_name),
                    comment: wstr(p.lgrmi1_comment),
                });
            }
            unsafe { ffi::NetApiBufferFree(buf as *mut _) };
        }
        if st != ffi::ERROR_MORE_DATA {
            break;
        }
    }
    out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    Ok(out)
}

/// 组成员 (LOCALGROUP_MEMBERS_INFO_3: `域\账户`)
pub fn list_members(group: &str) -> Result<Vec<MemberRow>, String> {
    let g = wide(group);
    let mut buf: *mut u8 = std::ptr::null_mut();
    let mut read: ffi::DWORD = 0;
    let mut total: ffi::DWORD = 0;
    let mut resume: ffi::DWORD_PTR = 0;
    let mut out = Vec::new();
    loop {
        let st = unsafe {
            ffi::NetLocalGroupGetMembers(
                std::ptr::null(),
                g.as_ptr(),
                3,
                &mut buf,
                ffi::MAX_PREFERRED_LENGTH,
                &mut read,
                &mut total,
                &mut resume,
            )
        };
        if st != 0 && st != ffi::ERROR_MORE_DATA {
            if !buf.is_null() {
                unsafe { ffi::NetApiBufferFree(buf as *mut _) };
            }
            return Err(net_err(st, "枚举组成员"));
        }
        if !buf.is_null() {
            for i in 0..read as usize {
                let p = unsafe { &*(buf as *const ffi::LOCALGROUP_MEMBERS_INFO_3).add(i) };
                out.push(MemberRow {
                    account: wstr(p.lgrmi3_domainandname),
                });
            }
            unsafe { ffi::NetApiBufferFree(buf as *mut _) };
            buf = std::ptr::null_mut();
        }
        if st != ffi::ERROR_MORE_DATA {
            break;
        }
    }
    out.sort_by(|a, b| a.account.to_lowercase().cmp(&b.account.to_lowercase()));
    Ok(out)
}

/// 创建本地用户 (需要管理员权限)
pub fn create_user(name: &str, password: &str) -> Result<(), String> {
    if name.trim().is_empty() {
        return Err("用户名不能为空".into());
    }
    if password.is_empty() {
        return Err("密码不能为空 (空密码受系统策略限制)".into());
    }
    let mut n = wide(name.trim());
    let mut pw = wide(password);
    let mut cm = wide("由 ToolRS 创建");
    let info = ffi::USER_INFO_1 {
        usri1_name: n.as_mut_ptr(),
        usri1_password: pw.as_mut_ptr(),
        usri1_comment: cm.as_mut_ptr(),
        usri1_flags: ffi::UF_SCRIPT | ffi::UF_NORMAL_ACCOUNT,
        usri1_script_path: std::ptr::null_mut(),
    };
    let mut parm: ffi::DWORD = 0;
    let st = unsafe {
        ffi::NetUserAdd(
            std::ptr::null(),
            1,
            &info as *const ffi::USER_INFO_1 as *const u8,
            &mut parm,
        )
    };
    if st != 0 {
        return Err(net_err(st, "创建用户"));
    }
    Ok(())
}

/// 启用/禁用账户 (flags 为当前已知标志, 整体回写)
pub fn set_disabled(name: &str, flags: u32, disabled: bool) -> Result<(), String> {
    let new_flags = if disabled {
        flags | ffi::UF_ACCOUNTDISABLE
    } else {
        flags & !ffi::UF_ACCOUNTDISABLE
    };
    let info = ffi::USER_INFO_1008 {
        usri1008_flags: new_flags,
    };
    let mut parm: ffi::DWORD = 0;
    let n = wide(name);
    let st = unsafe {
        ffi::NetUserSetInfo(
            std::ptr::null(),
            n.as_ptr(),
            1008,
            &info as *const ffi::USER_INFO_1008 as *const u8,
            &mut parm,
        )
    };
    if st != 0 {
        return Err(net_err(
            st,
            if disabled {
                "禁用账户"
            } else {
                "启用账户"
            },
        ));
    }
    Ok(())
}

/// 修改密码 (需要管理员权限; 目标为选中用户)
pub fn set_password(name: &str, password: &str) -> Result<(), String> {
    if password.is_empty() {
        return Err("密码不能为空".into());
    }
    let mut pw = wide(password);
    let info = ffi::USER_INFO_1003 {
        usri1003_password: pw.as_mut_ptr(),
    };
    let mut parm: ffi::DWORD = 0;
    let n = wide(name);
    let st = unsafe {
        ffi::NetUserSetInfo(
            std::ptr::null(),
            n.as_ptr(),
            1003,
            &info as *const ffi::USER_INFO_1003 as *const u8,
            &mut parm,
        )
    };
    if st != 0 {
        return Err(net_err(st, "修改密码"));
    }
    Ok(())
}

/// 删除本地用户 (需要管理员权限)
pub fn delete_user(name: &str) -> Result<(), String> {
    let n = wide(name);
    let st = unsafe { ffi::NetUserDel(std::ptr::null(), n.as_ptr()) };
    if st != 0 {
        return Err(net_err(st, "删除用户"));
    }
    Ok(())
}

/// 向本地组添加成员 (account: `user` 或 `DOMAIN\user`)
pub fn add_member(group: &str, account: &str) -> Result<(), String> {
    let mut a = wide(account.trim());
    let info = ffi::LOCALGROUP_MEMBERS_INFO_3 {
        lgrmi3_domainandname: a.as_mut_ptr(),
    };
    let g = wide(group);
    let st = unsafe {
        ffi::NetLocalGroupAddMembers(
            std::ptr::null(),
            g.as_ptr(),
            3,
            &info as *const ffi::LOCALGROUP_MEMBERS_INFO_3 as *const u8,
            1,
        )
    };
    if st != 0 {
        return Err(net_err(st, "添加组成员"));
    }
    Ok(())
}

/// 从本地组移除成员
pub fn del_member(group: &str, account: &str) -> Result<(), String> {
    let mut a = wide(account);
    let info = ffi::LOCALGROUP_MEMBERS_INFO_3 {
        lgrmi3_domainandname: a.as_mut_ptr(),
    };
    let g = wide(group);
    let st = unsafe {
        ffi::NetLocalGroupDelMembers(
            std::ptr::null(),
            g.as_ptr(),
            3,
            &info as *const ffi::LOCALGROUP_MEMBERS_INFO_3 as *const u8,
            1,
        )
    };
    if st != 0 {
        return Err(net_err(st, "移除组成员"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn user_flags_state() {
        assert_eq!(user_state(0x0201), "正常");
        assert_eq!(user_state(0x0201 | ffi::UF_ACCOUNTDISABLE), "已禁用");
        assert_eq!(user_state(0), "正常");
    }

    #[test]
    fn net_error_mapping() {
        assert!(net_err(5, "创建用户").contains("管理员"));
        assert!(net_err(2224, "创建用户").contains("已存在"));
        assert!(net_err(4242, "创建用户").contains("4242"));
    }

    #[test]
    fn netapi_resume_handle_is_pointer_sized() {
        assert_eq!(
            std::mem::size_of::<ffi::DWORD_PTR>(),
            std::mem::size_of::<*mut u8>(),
            "NetAPI resume_handle 必须与指针同宽，避免 x64 越界写入"
        );
    }
}

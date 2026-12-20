//! Win32 控件创建与操作辅助

use crate::ffi;
use crate::util::{wbuf, wide};

/// 创建子窗口/控件
pub fn create(
    parent: isize,
    class: &str,
    text: &str,
    style: ffi::DWORD,
    ex_style: ffi::DWORD,
    id: i32,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> isize {
    let cls = wide(class);
    let txt = wide(text);
    unsafe {
        let h = ffi::CreateWindowExW(
            ex_style,
            cls.as_ptr(),
            txt.as_ptr(),
            style | ffi::WS_CHILD | ffi::WS_VISIBLE,
            x,
            y,
            w,
            h,
            parent,
            id as ffi::HANDLE,
            ffi::GetModuleHandleW(std::ptr::null()),
            std::ptr::null_mut(),
        );
        if h != 0 {
            let font = ffi::GetStockObject(ffi::DEFAULT_GUI_FONT);
            ffi::SendMessageW(h, ffi::WM_SETFONT, font as usize, ffi::TRUE as isize);
        }
        h
    }
}

/// 普通按钮
pub fn button(parent: isize, text: &str, id: i32, x: i32, y: i32, w: i32, h: i32) -> isize {
    create(
        parent,
        "BUTTON",
        text,
        ffi::WS_TABSTOP | ffi::BS_PUSHBUTTON,
        0,
        id,
        x,
        y,
        w,
        h,
    )
}

/// 复选框
pub fn checkbox(parent: isize, text: &str, id: i32, x: i32, y: i32, w: i32, h: i32) -> isize {
    create(
        parent,
        "BUTTON",
        text,
        ffi::BS_AUTOCHECKBOX | ffi::WS_TABSTOP,
        0,
        id,
        x,
        y,
        w,
        h,
    )
}

/// 静态文本标签
pub fn label(parent: isize, text: &str, x: i32, y: i32, w: i32, h: i32) -> isize {
    create(parent, "STATIC", text, ffi::SS_LEFT, 0, 0, x, y, w, h)
}

/// 单行编辑框
pub fn edit_line(parent: isize, id: i32, x: i32, y: i32, w: i32, h: i32, readonly: bool) -> isize {
    let mut style =
        ffi::WS_TABSTOP | ffi::ES_LEFT | ffi::ES_AUTOHSCROLL | ffi::WS_BORDER;
    if readonly {
        style |= ffi::ES_READONLY;
    }
    create(
        parent,
        "EDIT",
        "",
        style,
        ffi::WS_EX_CLIENTEDGE,
        id,
        x,
        y,
        w,
        h,
    )
}

/// 多行编辑框
pub fn edit_multi(
    parent: isize,
    id: i32,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    readonly: bool,
) -> isize {
    let mut style = ffi::WS_TABSTOP
        | ffi::ES_LEFT
        | ffi::ES_MULTILINE
        | ffi::ES_AUTOVSCROLL
        | ffi::ES_WANTRETURN
        | ffi::WS_VSCROLL
        | ffi::WS_BORDER;
    if readonly {
        style |= ffi::ES_READONLY;
    }
    create(
        parent,
        "EDIT",
        "",
        style,
        ffi::WS_EX_CLIENTEDGE,
        id,
        x,
        y,
        w,
        h,
    )
}

/// 下拉列表框 (ComboBox)
pub fn combo(parent: isize, id: i32, x: i32, y: i32, w: i32, h: i32) -> isize {
    create(
        parent,
        "ComboBox32",
        "",
        ffi::WS_TABSTOP | ffi::CBS_DROPDOWNLIST | ffi::CBS_HASSTRINGS,
        0,
        id,
        x,
        y,
        w,
        h,
    )
}

// ---------------------------------------------------------------------------
// 文本
// ---------------------------------------------------------------------------

pub fn set_text(h: impl std::borrow::Borrow<isize>, text: &str) {
    let h = *h.borrow();
    let t = wide(text);
    unsafe { ffi::SetWindowTextW(h, t.as_ptr()) };
}

pub fn get_text(h: impl std::borrow::Borrow<isize>) -> String {
    let h = *h.borrow();
    unsafe {
        let len = ffi::SendMessageW(h, ffi::WM_GETTEXTLENGTH, 0, 0) as usize;
        let mut buf = vec![0u16; len + 1];
        let n = ffi::SendMessageW(h, ffi::WM_GETTEXT, buf.len(), buf.as_mut_ptr() as isize) as usize;
        wbuf(&buf[..n.min(buf.len())])
    }
}

pub fn show(h: impl std::borrow::Borrow<isize>, visible: bool) {
    let h = *h.borrow();
    unsafe {
        ffi::ShowWindow(h, if visible { ffi::SW_SHOW } else { ffi::SW_HIDE });
    }
}

#[allow(dead_code)]
pub fn enable(h: impl std::borrow::Borrow<isize>, on: bool) {
    let h = *h.borrow();
    unsafe {
        ffi::EnableWindow(h, if on { ffi::TRUE } else { ffi::FALSE });
    }
}

// ---------------------------------------------------------------------------
// 消息框
// ---------------------------------------------------------------------------

pub fn msgbox(parent: isize, text: &str, title: &str, flags: u32) -> i32 {
    let t = wide(text);
    let c = wide(title);
    unsafe { ffi::MessageBoxW(parent, t.as_ptr(), c.as_ptr(), flags) }
}

pub fn info(parent: isize, text: &str) {
    msgbox(
        parent,
        text,
        "ToolRS",
        ffi::MB_OK | ffi::MB_ICONINFORMATION | ffi::MB_TASKMODAL,
    );
}

pub fn error(parent: isize, text: &str) {
    msgbox(
        parent,
        text,
        "ToolRS - 错误",
        ffi::MB_OK | ffi::MB_ICONERROR | ffi::MB_TASKMODAL,
    );
}

pub fn confirm(parent: isize, text: &str) -> bool {
    let r = msgbox(
        parent,
        text,
        "确认",
        ffi::MB_YESNO | ffi::MB_ICONWARNING | ffi::MB_TASKMODAL,
    );
    r == ffi::IDYES
}

// ---------------------------------------------------------------------------
// 列表视图 (SysListView32)
// ---------------------------------------------------------------------------

pub fn listview(parent: isize, id: i32, x: i32, y: i32, w: i32, h: i32) -> isize {
    let lv = create(
        parent,
        "SysListView32",
        "",
        ffi::WS_TABSTOP | ffi::LVS_REPORT | ffi::LVS_SHOWSELALWAYS | ffi::LVS_NOSORTHEADER,
        ffi::WS_EX_CLIENTEDGE,
        id,
        x,
        y,
        w,
        h,
    );
    unsafe {
        ffi::SendMessageW(
            lv,
            ffi::LVM_SETEXTENDEDLISTVIEWSTYLE,
            (ffi::LVS_EX_GRIDLINES | ffi::LVS_EX_FULLROWSELECT) as usize,
            (ffi::LVS_EX_GRIDLINES | ffi::LVS_EX_FULLROWSELECT) as isize,
        );
    }
    lv
}

/// 添加列: (标题, 宽度, 右对齐?)
pub fn lv_columns(lv: isize, cols: &[(&str, i32, bool)]) {
    for (i, (title, width, right)) in cols.iter().enumerate() {
        let mut col: ffi::LVCOLUMNW = unsafe { std::mem::zeroed() };
        col.mask = ffi::LVCF_FMT | ffi::LVCF_WIDTH | ffi::LVCF_TEXT | ffi::LVCF_SUBITEM;
        col.fmt = if *right {
            ffi::LVCFMT_RIGHT
        } else {
            ffi::LVCFMT_LEFT
        };
        col.cx = *width;
        col.iSubItem = i as i32;
        let mut t = wide(title);
        col.pszText = t.as_mut_ptr();
        col.cchTextMax = t.len() as i32;
        unsafe {
            ffi::SendMessageW(lv, ffi::LVM_INSERTCOLUMNW, i, &col as *const ffi::LVCOLUMNW as isize);
        }
    }
}

pub fn lv_clear(lv: isize) {
    unsafe { ffi::SendMessageW(lv, ffi::LVM_DELETEALLITEMS, 0, 0) };
}

/// 追加一行，返回行号
pub fn lv_add_row(lv: isize, cells: &[String]) -> i32 {
    if cells.is_empty() {
        return -1;
    }
    unsafe {
        let idx =
            ffi::SendMessageW(lv, ffi::LVM_GETITEMCOUNT, 0, 0) as i32;
        let mut item: ffi::LVITEMW = std::mem::zeroed();
        item.mask = ffi::LVIF_TEXT;
        item.iItem = idx;
        let mut t0 = wide(&cells[0]);
        item.pszText = t0.as_mut_ptr();
        item.cchTextMax = t0.len() as i32;
        let row = ffi::SendMessageW(lv, ffi::LVM_INSERTITEMW, 0, &item as *const ffi::LVITEMW as isize);
        for (i, cell) in cells[1..].iter().enumerate() {
            let mut sub: ffi::LVITEMW = std::mem::zeroed();
            sub.mask = ffi::LVIF_TEXT;
            sub.iItem = row as i32;
            sub.iSubItem = i as i32 + 1;
            let mut t = wide(cell);
            sub.pszText = t.as_mut_ptr();
            sub.cchTextMax = t.len() as i32;
            ffi::SendMessageW(lv, ffi::LVM_SETITEMTEXTW, row as usize, &sub as *const ffi::LVITEMW as isize);
        }
        row as i32
    }
}

/// 当前选中行 (无则 None)
pub fn lv_selected(lv: isize) -> Option<i32> {
    let r = unsafe {
        ffi::SendMessageW(
            lv,
            ffi::LVM_GETNEXTITEM,
            usize::MAX, // -1
            ffi::LVNI_SELECTED as isize,
        )
    };
    if r < 0 {
        None
    } else {
        Some(r as i32)
    }
}

/// 读取某行所有列
pub fn lv_row(lv: isize, row: i32, cols: usize) -> Vec<String> {
    let mut out = Vec::with_capacity(cols);
    for c in 0..cols {
        let mut item: ffi::LVITEMW = unsafe { std::mem::zeroed() };
        item.mask = ffi::LVIF_TEXT;
        item.iItem = row;
        item.iSubItem = c as i32;
        let mut buf = vec![0u16; 1024];
        item.pszText = buf.as_mut_ptr();
        item.cchTextMax = buf.len() as i32;
        unsafe {
            ffi::SendMessageW(
                lv,
                ffi::LVM_GETITEMTEXTW,
                row as usize,
                &item as *const ffi::LVITEMW as isize,
            );
        }
        out.push(wbuf(&buf));
    }
    out
}

// ---------------------------------------------------------------------------
// 下拉框
// ---------------------------------------------------------------------------

pub fn combo_add(h: impl std::borrow::Borrow<isize>, text: &str) {
    let h = *h.borrow();
    let t = wide(text);
    unsafe {
        ffi::SendMessageW(h, ffi::CB_ADDSTRING, 0, t.as_ptr() as isize);
    }
}

#[allow(dead_code)]
pub fn combo_clear(h: impl std::borrow::Borrow<isize>) {
    let h = *h.borrow();
    unsafe { ffi::SendMessageW(h, ffi::CB_RESETCONTENT, 0, 0) };
}

pub fn combo_selected(h: impl std::borrow::Borrow<isize>) -> Option<usize> {
    let h = *h.borrow();
    let r = unsafe { ffi::SendMessageW(h, ffi::CB_GETCURSEL, 0, 0) };
    if r < 0 {
        None
    } else {
        Some(r as usize)
    }
}

#[allow(dead_code)]
pub fn combo_select(h: impl std::borrow::Borrow<isize>, idx: usize) {
    let h = *h.borrow();
    unsafe {
        ffi::SendMessageW(h, ffi::CB_SETCURSEL, idx, 0);
    }
}

// ---------------------------------------------------------------------------
// 复选框
// ---------------------------------------------------------------------------

pub fn checked(h: impl std::borrow::Borrow<isize>) -> bool {
    let h = *h.borrow();
    unsafe { ffi::SendMessageW(h, ffi::BM_GETCHECK, 0, 0) == ffi::BST_CHECKED }
}

pub fn set_checked(h: impl std::borrow::Borrow<isize>, on: bool) {
    let h = *h.borrow();
    unsafe {
        ffi::SendMessageW(
            h,
            ffi::BM_SETCHECK,
            0,
            if on { ffi::BST_CHECKED } else { ffi::BST_UNCHECKED },
        );
    }
}

// ---------------------------------------------------------------------------
// 文件对话框
// ---------------------------------------------------------------------------

/// 通用打开/保存文件对话框。filter: [(描述, 通配符), …]
pub fn file_dialog(
    parent: isize,
    title: &str,
    filter: &[(&str, &str)],
    default_name: Option<&str>,
    save: bool,
) -> Option<String> {
    let mut filter_w: Vec<u16> = Vec::new();
    for (desc, pattern) in filter {
        filter_w.extend(wide(desc));
        filter_w.extend(wide(pattern));
    }
    filter_w.push(0); // 结尾双 NUL

    let mut buf = vec![0u16; 4096];
    if let Some(name) = default_name {
        let w = wide(name);
        buf[..w.len()].copy_from_slice(&w);
    }

    let title_w = wide(title);
    let mut ofn: ffi::OPENFILENAMEW = unsafe { std::mem::zeroed() };
    ofn.lStructSize = std::mem::size_of::<ffi::OPENFILENAMEW>() as ffi::DWORD;
    ofn.hwndOwner = parent;
    ofn.lpstrFilter = filter_w.as_ptr();
    ofn.nFilterIndex = 1;
    ofn.lpstrFile = buf.as_mut_ptr();
    ofn.nMaxFile = buf.len() as ffi::DWORD;
    ofn.lpstrTitle = title_w.as_ptr();
    ofn.Flags = ffi::OFN_PATHMUSTEXIST
        | ffi::OFN_NOCHANGEDIR
        | if save {
            ffi::OFN_OVERWRITEPROMPT
        } else {
            ffi::OFN_FILEMUSTEXIST | ffi::OFN_HIDEREADONLY
        };

    let ok = unsafe {
        if save {
            ffi::GetSaveFileNameW(&mut ofn)
        } else {
            ffi::GetOpenFileNameW(&mut ofn)
        }
    };
    if ok == 0 {
        return None;
    }
    Some(wbuf(&buf))
}

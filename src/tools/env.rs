//! env — 环境变量列表

use crate::ffi;
use crate::util::*;

pub fn run(args: &[String]) {
    let filter = args.first().map(|s| s.to_lowercase());

    let block = unsafe { ffi::GetEnvironmentStringsW() };
    if block.is_null() {
        fail(&format!("读取环境变量失败: {}", last_error()));
    }
    // 块格式: "K=V\0K=V\0\0"
    let mut items: Vec<String> = Vec::new();
    unsafe {
        let mut p = block;
        while *p != 0 {
            let mut len = 0;
            while *p.add(len) != 0 {
                len += 1;
            }
            let entry = String::from_utf16_lossy(std::slice::from_raw_parts(p, len));
            p = p.add(len + 1);
            items.push(entry);
        }
        ffi::FreeEnvironmentStringsW(block);
    }

    items.sort_by(|a, b| a.to_lowercase().cmp(&b.to_lowercase()));
    let mut shown = 0;
    println!();
    println!("\x1b[1m== 环境变量 ==\x1b[0m");
    for item in &items {
        if let Some(f) = &filter {
            if !item.to_lowercase().contains(f.as_str()) {
                continue;
            }
        }
        match item.split_once('=') {
            Some((k, v)) => println!("  {k:<32} = {v}"),
            None => println!("  {item}"),
        }
        shown += 1;
    }
    if shown == 0 {
        println!("  (无匹配项)");
    } else {
        println!();
        println!("  共 {shown} 项");
    }
    println!();
}
